//! MEETINGS — small meetings on the home node (MEETINGS-AND-WORK.md
//! §§1–2, slice M1): a meeting is a room with a door, never a link.
//! The room rests here, in `meetings.json` (0600) in the state dir,
//! a shops/library-shaped file store: one Mutex-guarded snapshot,
//! written through on every change via the atomic private-file
//! helper. The room holds its name, its members, its stage (at
//! most 9), its ordered hand queue, its floor voices, and its
//! thread — the posts are the room's written record (§2.3), capped
//! at the last 500.
//!
//! LiveKit is a dumb media pipe the Core commands (§1.2): this
//! module also carries the hand-rolled plumbing — the HS256
//! access-token JWTs the Core mints for named members of named
//! rooms, and the Twirp client the Core speaks to the SFU with
//! (room admin, server side). No new crates: the HMAC is
//! hand-rolled over the sha2 + base64 already on the shelf.
//!
//! Hearth rooms are sealed by default (§1.4): a 32-byte E2EE key
//! is minted at creation and spoken ONLY in a member's join
//! answer — never in a list or detail view. Relay placement
//! exists in the shape (the door will say which it is) but
//! creating one refuses plainly until slice M2.
//!
//! Meetings are never recorded. There is no such code here, no
//! such road, and no such word as a feature anywhere in this
//! module — §2.4's law is absence, not a setting.

use crate::{
    accounts::AccountsStore,
    config::CoreConfig,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const MEETINGS_FILE: &str = "meetings.json";

/// The plain words an unlit meetings room is answered with: when
/// the LiveKit keys are not set on this house, every meetings
/// road speaks this one sentence — never a fake empty room list
/// (the Library's unlit precedent).
pub const UNLIT_WORDS: &str = "Meetings are not set on this house yet.";

/// The stage holds 9 (§1.1): a 3×3 of faces big enough to read.
pub const STAGE_CAP: usize = 9;
/// The thread keeps its last 500 posts (§2.3).
pub const POSTS_CAP: usize = 500;
/// A room post's bound, in letters.
pub const POST_MAX_CHARS: usize = 2000;
/// A room name's bound, in letters.
pub const NAME_MAX_CHARS: usize = 80;
/// The hearth cap when the config names none (§1.3's default).
pub const DEFAULT_HEARTH_CAP: u32 = 12;

/// Where a room's media runs (§1.3): the host's home node, or
/// the kingdom's relay. M1 builds Hearth only; the Relay shape
/// stands so the door can say which it is when M2 lands.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Hearth,
    Relay,
}

impl Placement {
    pub fn as_str(&self) -> &'static str {
        match self {
            Placement::Hearth => "hearth",
            Placement::Relay => "relay",
        }
    }

    pub fn parse(raw: &str) -> Option<Placement> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "hearth" => Some(Placement::Hearth),
            "relay" => Some(Placement::Relay),
            _ => None,
        }
    }
}

/// One post in a room's thread (§2.3): a member's words, or a
/// system line the room itself speaks when a host acts (§2.2 —
/// host actions are visible in the room's record).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RoomPost {
    pub author: String,
    pub body: String,
    pub at: u64,
    #[serde(default)]
    pub system: bool,
}

/// One meeting room. `e2ee_key` rests in the record so the join
/// road can speak it to members; it is NEVER serialized into a
/// list or detail view — the view builders in this module leave
/// it out on purpose, and the tests pin that.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub host: String,
    #[serde(default)]
    pub members: Vec<String>,
    pub placement: Placement,
    pub cap: u32,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<u64>,
    pub sealed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e2ee_key: Option<String>,
    #[serde(default)]
    pub stage: Vec<String>,
    #[serde(default)]
    pub hands: Vec<String>,
    #[serde(default)]
    pub voice: Vec<String>,
    #[serde(default)]
    pub posts: Vec<RoomPost>,
    pub created_at: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct MeetingData {
    #[serde(default)]
    rooms: Vec<Room>,
}

/// File-backed store for the meeting rooms.
pub struct MeetingStore {
    path: PathBuf,
    data: Mutex<MeetingData>,
    /// The house's hearth cap from the config — a room's cap is
    /// clamped to it at creation, whatever was asked for.
    hearth_cap: u32,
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

pub fn load_meeting_store(base_dir: Option<&Path>, config: &CoreConfig) -> AppResult<MeetingStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    MeetingStore::load_from_path(dir.join(MEETINGS_FILE), config.meetings_hearth_cap)
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

/// THE FAMILY GATE (KIDS-MODE §5, MEETINGS-AND-WORK §5): when
/// the caller stands in the family class — the ONE combined
/// `is_family` check the accounts store exposes — every other
/// member of the room must stand inside the caller's family
/// circle: their linked parents, the accounts whose family link
/// names the caller, and the accounts sharing a linked parent
/// (see `AccountsStore::family_circle`). Enforced at creation
/// and again at join-token mint, because a room's list can
/// change its meaning as links change. Refusals are plain words.
pub fn family_gate(accounts: &AccountsStore, caller: &str, others: &[String]) -> AppResult<()> {
    if !accounts.is_family(caller) {
        return Ok(());
    }
    let circle = accounts.family_circle(caller);
    for other in others {
        if other != caller && !circle.iter().any(|name| name == other) {
            return Err(format!(
                "{other} is outside your family circle, so they cannot be in a family member's meeting room."
            ));
        }
    }
    Ok(())
}

impl MeetingStore {
    pub fn load_from_path(path: PathBuf, hearth_cap: u32) -> AppResult<Self> {
        let data: MeetingData = load_json(&path, "the meetings store")?;
        Ok(Self {
            path,
            data: Mutex::new(data),
            hearth_cap: if hearth_cap == 0 { DEFAULT_HEARTH_CAP } else { hearth_cap },
        })
    }

    pub fn hearth_cap(&self) -> u32 {
        self.hearth_cap
    }

    fn save(&self, data: &MeetingData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the meetings store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Create a room. The caller is host and first member, and
    /// stands on the stage from creation. Every named member
    /// must be an existing account — an unknown name refuses in
    /// plain words and nothing is written. The cap is the
    /// smaller of what was asked (or the house cap) and the
    /// house cap. A sealed room (every hearth room, §1.4) is
    /// minted its E2EE key here, at creation.
    #[allow(clippy::too_many_arguments)]
    pub fn create_room(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        name: &str,
        members_in: &[String],
        placement: Placement,
        persistent: bool,
        scheduled_at: Option<u64>,
        requested_cap: Option<u32>,
        now: u64,
    ) -> AppResult<Room> {
        let caller = normalize(caller);
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
            return Err("a meeting room's name is spoken in 1 to 80 letters".to_string());
        }
        if placement == Placement::Relay {
            return Err(
                "Relay rooms are not open yet — meetings run on this house's hearth for now."
                    .to_string(),
            );
        }
        let mut members: Vec<String> = vec![caller.clone()];
        for raw in members_in {
            let member = normalize(raw);
            if member.is_empty() || members.iter().any(|held| held == &member) {
                continue;
            }
            if !accounts.member_exists(&member) {
                return Err(format!(
                    "No member named '{member}' stands in this house, so the room cannot name them."
                ));
            }
            members.push(member);
        }
        family_gate(accounts, &caller, &members)?;
        let cap = requested_cap
            .unwrap_or(self.hearth_cap)
            .min(self.hearth_cap);
        if cap == 0 {
            return Err("a meeting room must hold at least one person".to_string());
        }
        let sealed = placement == Placement::Hearth;
        let e2ee_key = if sealed {
            let mut bytes = [0_u8; 32];
            getrandom::fill(&mut bytes)
                .map_err(|error| format!("Could not draw randomness: {error}"))?;
            Some(B64.encode(bytes))
        } else {
            None
        };
        let room = Room {
            id: Uuid::new_v4().to_string(),
            name,
            host: caller.clone(),
            members,
            placement,
            cap,
            persistent,
            scheduled_at,
            sealed,
            e2ee_key,
            stage: vec![caller],
            hands: Vec::new(),
            voice: Vec::new(),
            posts: Vec::new(),
            created_at: now,
        };
        let mut data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        data.rooms.push(room.clone());
        self.save(&data)?;
        Ok(room)
    }

    /// One room as a member may know it: `None` when the room
    /// does not stand OR the caller is not on its list — the
    /// house's no-oracle shape, so the two are one answer.
    pub fn room_for_member(&self, id: &str, caller: &str) -> AppResult<Option<Room>> {
        let caller = normalize(caller);
        let data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        Ok(data
            .rooms
            .iter()
            .find(|room| room.id == id && room.members.iter().any(|m| m == &caller))
            .cloned())
    }

    /// Every room the caller stands in, oldest first.
    pub fn rooms_for(&self, caller: &str) -> AppResult<Vec<Room>> {
        let caller = normalize(caller);
        let data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        Ok(data
            .rooms
            .iter()
            .filter(|room| room.members.iter().any(|m| m == &caller))
            .cloned()
            .collect())
    }

    fn room_mut<'a>(data: &'a mut MeetingData, id: &str, caller: &str) -> AppResult<&'a mut Room> {
        data.rooms
            .iter_mut()
            .find(|room| room.id == id && room.members.iter().any(|m| m == caller))
            .ok_or_else(|| "No such meeting room.".to_string())
    }

    fn keep_posts_capped(room: &mut Room) {
        if room.posts.len() > POSTS_CAP {
            let excess = room.posts.len() - POSTS_CAP;
            room.posts.drain(..excess);
        }
    }

    /// A member speaks in the room's thread (§2.3).
    pub fn post(&self, id: &str, caller: &str, body: &str, now: u64) -> AppResult<Room> {
        let caller = normalize(caller);
        let body = body.trim().to_string();
        if body.is_empty() {
            return Err("a post needs words".to_string());
        }
        if body.chars().count() > POST_MAX_CHARS {
            return Err("a post is spoken in at most 2000 letters".to_string());
        }
        let mut data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        let room = Self::room_mut(&mut data, id, &caller)?;
        room.posts.push(RoomPost { author: caller, body, at: now, system: false });
        Self::keep_posts_capped(room);
        let room = room.clone();
        self.save(&data)?;
        Ok(room)
    }

    /// Raise or lower the caller's own hand — no one else's.
    /// The queue keeps its order; raising a raised hand is a
    /// no-op, lowering removes the hand where it stands.
    pub fn set_hand(&self, id: &str, caller: &str, up: bool) -> AppResult<Room> {
        let caller = normalize(caller);
        let mut data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        let room = Self::room_mut(&mut data, id, &caller)?;
        if up {
            if !room.hands.iter().any(|hand| hand == &caller) {
                room.hands.push(caller);
            }
        } else {
            room.hands.retain(|hand| hand != &caller);
        }
        let room = room.clone();
        self.save(&data)?;
        Ok(room)
    }

    /// Leave the live standing of a room: the caller steps off
    /// the stage and out of the hand queue and the voice list.
    /// The host leaving keeps the host role — the room is
    /// theirs; they have only stepped out of the meeting.
    pub fn leave(&self, id: &str, caller: &str) -> AppResult<Room> {
        let caller = normalize(caller);
        let mut data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        let room = Self::room_mut(&mut data, id, &caller)?;
        room.stage.retain(|name| name != &caller);
        room.hands.retain(|name| name != &caller);
        room.voice.retain(|name| name != &caller);
        let room = room.clone();
        self.save(&data)?;
        Ok(room)
    }

    /// Record a host action's state change — called by the road
    /// ONLY after the media truth has been applied at the SFU
    /// (the road speaks to LiveKit first; this store never
    /// pretends a media act happened that the SFU refused).
    /// Every successful action appends its system line to the
    /// thread in plain words (§2.2).
    ///
    /// `remove` is a removal from the MEETING — the live session:
    /// the member is stripped of stage, hands, and voice, but
    /// stays on the room's member list. A room is not a ban; the
    /// member may knock again, and only a fresh room changes who
    /// a room is for.
    pub fn apply_host_action(
        &self,
        id: &str,
        host: &str,
        action: &str,
        member: &str,
        now: u64,
    ) -> AppResult<Room> {
        let host = normalize(host);
        let member = normalize(member);
        let mut data = self.data.lock().map_err(|_| "Meetings lock failed".to_string())?;
        // Host-only, checked where the record lives: the caller
        // must be this room's host, the target its member.
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.id == id)
            .ok_or_else(|| "No such meeting room.".to_string())?;
        if room.host != host {
            return Err("Only the room's host may do that.".to_string());
        }
        if !room.members.iter().any(|held| held == &member) {
            return Err(format!("'{member}' is not a member of this room."));
        }
        let line = match action {
            "stage" => {
                if !room.stage.iter().any(|held| held == &member) {
                    if room.stage.len() >= STAGE_CAP {
                        return Err(
                            "The stage holds 9 — move someone back to the floor first."
                                .to_string(),
                        );
                    }
                    room.stage.push(member.clone());
                }
                room.hands.retain(|hand| hand != &member);
                format!("{host} raised {member} to the stage")
            }
            "floor" => {
                room.stage.retain(|held| held != &member);
                format!("{host} moved {member} back to the floor")
            }
            "voice" => {
                if !room.voice.iter().any(|held| held == &member) {
                    room.voice.push(member.clone());
                }
                format!("{host} gave {member} the voice")
            }
            "unvoice" => {
                room.voice.retain(|held| held != &member);
                format!("{host} took the voice from {member}")
            }
            "mute" => format!("{host} muted {member}"),
            "remove" => {
                room.stage.retain(|held| held != &member);
                room.hands.retain(|hand| hand != &member);
                room.voice.retain(|held| held != &member);
                format!("{host} removed {member} from the meeting")
            }
            "pass_host" => {
                room.host = member.clone();
                format!("{host} passed the host to {member}")
            }
            _ => return Err("That is not a host action.".to_string()),
        };
        room.posts.push(RoomPost { author: host.clone(), body: line, at: now, system: true });
        Self::keep_posts_capped(room);
        let room = room.clone();
        self.save(&data)?;
        Ok(room)
    }
}

/// A room as its door shows it (§1.3, §2.1): name, host, members,
/// placement, cap, seal, persistence, the hour when one stands,
/// who is present right now, and the live standing — stage and
/// hands. `present` is the SFU's own count: a number when the
/// SFU answered, `null` when it could not be reached — never a
/// faked figure. The E2EE key is NOT on the door, ever.
pub fn door_json(room: &Room, present: Option<usize>) -> Value {
    json!({
        "id": room.id,
        "name": room.name,
        "host": room.host,
        "members": room.members,
        "placement": room.placement.as_str(),
        "cap": room.cap,
        "sealed": room.sealed,
        "persistent": room.persistent,
        "scheduled_at": room.scheduled_at,
        "present": present,
        "stage": room.stage,
        "hands": room.hands,
        "voice": room.voice,
        "created_at": room.created_at,
    })
}

/// The door view plus the thread — the detail a member reads.
pub fn detail_json(room: &Room, present: Option<usize>) -> Value {
    let mut view = door_json(room, present);
    view["posts"] = json!(room.posts);
    view
}

// ----------------------------------------------------------------
// LiveKit plumbing: the Core's tokens and its Twirp hand.
// ----------------------------------------------------------------

fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// HMAC-SHA256, hand-rolled over `sha2` (RFC 2104): the house's
/// `hmac` crate pairs with the older digest line `sha2` 0.11 no
/// longer speaks, so the twenty lines live here rather than
/// dragging a second digest version into the tree. Keys longer
/// than the 64-byte block are hashed first, per the RFC.
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0_u8; BLOCK];
    if key.len() > BLOCK {
        key_block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(BLOCK + message.len());
    inner.extend(key_block.iter().map(|byte| byte ^ 0x36));
    inner.extend_from_slice(message);
    let inner_hash = Sha256::digest(&inner);
    let mut outer = Vec::with_capacity(BLOCK + inner_hash.len());
    outer.extend(key_block.iter().map(|byte| byte ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&Sha256::digest(&outer));
    out
}

fn sign_hs256(secret: &str, signing_input: &str) -> String {
    b64url(&hmac_sha256(secret.as_bytes(), signing_input.as_bytes()))
}

fn jwt_hs256(secret: &str, claims: &Value) -> String {
    let header = b64url(
        serde_json::to_string(&json!({ "alg": "HS256", "typ": "JWT" }))
            .expect("header serializes")
            .as_bytes(),
    );
    let payload = b64url(serde_json::to_string(claims).expect("claims serialize").as_bytes());
    let input = format!("{header}.{payload}");
    format!("{input}.{}", sign_hs256(secret, &input))
}

/// What a member may do in the room, by standing (§1.1): the
/// stage publishes camera, microphone, screen share and its
/// audio, plus data; a floor voice publishes microphone only;
/// the floor publishes nothing. Everyone may subscribe.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub can_publish: bool,
    pub can_publish_data: bool,
    /// The restricted source list, when the standing is narrower
    /// than "everything a stage member may send". `None` on the
    /// stage means no restriction beyond can_publish itself.
    pub can_publish_sources: Option<Vec<String>>,
}

pub fn grant_for(stage: bool, voice: bool) -> Grant {
    if stage {
        Grant {
            can_publish: true,
            can_publish_data: true,
            can_publish_sources: Some(
                ["camera", "microphone", "screen_share", "screen_share_audio"]
                    .iter()
                    .map(|source| source.to_string())
                    .collect(),
            ),
        }
    } else if voice {
        Grant {
            can_publish: true,
            can_publish_data: false,
            can_publish_sources: Some(vec!["microphone".to_string()]),
        }
    } else {
        Grant { can_publish: false, can_publish_data: false, can_publish_sources: None }
    }
}

/// The Core's hand on the LiveKit pipe: the coordinates clients
/// are handed (the hearth URL), the coordinates the Core itself
/// speaks to (the API URL), and the key pair the Core signs
/// with. Built at bind from the config; `None` (unlit) when any
/// piece is missing — the meetings roads then speak the one
/// unlit sentence and nothing here is ever reached.
#[derive(Clone)]
pub struct LiveKit {
    pub hearth_url: String,
    api_url: String,
    api_key: String,
    secret: String,
    http: reqwest::Client,
}

impl LiveKit {
    /// Build from the config, reading the API secret from its
    /// file (the `turn_secret_file` precedent: the secret itself
    /// never sits in the config). A secret file that cannot be
    /// read leaves the house unlit, logged plainly — never fatal.
    pub fn from_config(config: &CoreConfig, http: reqwest::Client) -> Option<LiveKit> {
        let hearth_url = config.livekit_hearth_url.clone()?;
        let api_url = config.livekit_api_url.clone()?;
        let api_key = config.livekit_api_key.clone()?;
        let secret_path = config.livekit_api_secret_file.clone()?;
        let secret = match std::fs::read_to_string(&secret_path) {
            Ok(text) => text.trim().to_string(),
            Err(error) => {
                eprintln!(
                    "meetings: could not read LiveKit secret file {secret_path} ({error}); meetings stand unlit"
                );
                return None;
            }
        };
        if secret.is_empty() {
            eprintln!("meetings: the LiveKit secret file {secret_path} is empty; meetings stand unlit");
            return None;
        }
        Some(LiveKit {
            hearth_url,
            api_url: api_url.trim_end_matches('/').to_string(),
            api_key,
            secret,
            http,
        })
    }

    /// A directly-built pipe for tests and lab states.
    pub fn new(hearth_url: String, api_url: String, api_key: String, secret: String) -> LiveKit {
        LiveKit {
            hearth_url,
            api_url: api_url.trim_end_matches('/').to_string(),
            api_key,
            secret,
            http: reqwest::Client::new(),
        }
    }

    /// Mint a member's access token for one room (§1.2): two
    /// hours, named for the member, carrying exactly the grants
    /// their standing earns — no more.
    pub fn access_token(&self, room_id: &str, member: &str, grant: &Grant, now: u64) -> String {
        let mut video = json!({
            "roomJoin": true,
            "room": room_id,
            "canPublish": grant.can_publish,
            "canSubscribe": true,
            "canPublishData": grant.can_publish_data,
        });
        if let Some(sources) = &grant.can_publish_sources {
            video["canPublishSources"] = json!(sources);
        }
        let claims = json!({
            "iss": self.api_key,
            "sub": member,
            "name": member,
            "iat": now,
            "nbf": now,
            "exp": now + 2 * 60 * 60,
            "jti": Uuid::new_v4().to_string(),
            "video": video,
        });
        jwt_hs256(&self.secret, &claims)
    }

    /// The server token the Twirp calls ride on: room admin for
    /// the one room in question, ten minutes, spoken as the Core.
    fn server_token(&self, room_id: &str, now: u64) -> String {
        let claims = json!({
            "iss": self.api_key,
            "sub": "macksie-core",
            "iat": now,
            "nbf": now,
            "exp": now + 10 * 60,
            "jti": Uuid::new_v4().to_string(),
            "video": { "roomAdmin": true, "room": room_id },
        });
        jwt_hs256(&self.secret, &claims)
    }

    async fn twirp(&self, room_id: &str, method: &str, body: Value, now: u64) -> AppResult<Value> {
        let url = format!("{}/twirp/livekit.RoomService/{method}", self.api_url);
        let response = self
            .http
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.server_token(room_id, now)))
            .header("Content-Type", "application/json")
            .json(&body)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .map_err(|error| format!("The meeting room could not be reached ({error})."))?;
        if !response.status().is_success() {
            return Err(format!(
                "The meeting room answered {} to {method}.",
                response.status()
            ));
        }
        response
            .json::<Value>()
            .await
            .map_err(|error| format!("The meeting room's answer would not read ({error})."))
    }

    /// Who is in the room right now, by the SFU's own word. An
    /// error is an error — the caller decides what honesty
    /// requires (the list road shows `null`; the join road
    /// refuses) — and a room the SFU has never heard of answers
    /// as an empty room, which is the truth of it.
    pub async fn list_participants(
        &self,
        room_id: &str,
        now: u64,
    ) -> AppResult<Vec<ParticipantInfo>> {
        let answer = self
            .twirp(room_id, "ListParticipants", json!({ "room": room_id }), now)
            .await?;
        let participants = answer
            .get("participants")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|participant| ParticipantInfo {
                identity: participant
                    .get("identity")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                track_sids: participant
                    .get("tracks")
                    .and_then(Value::as_array)
                    .map(|tracks| {
                        tracks
                            .iter()
                            .filter_map(|track| {
                                track.get("sid").and_then(Value::as_str).map(str::to_string)
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        Ok(participants)
    }

    /// Set one participant's permission at the SFU — the media
    /// truth behind a stage/floor/voice change. Sources ride in
    /// the protobuf-JSON enum spelling LiveKit's Twirp speaks.
    pub async fn update_permission(
        &self,
        room_id: &str,
        identity: &str,
        grant: &Grant,
        now: u64,
    ) -> AppResult<()> {
        let mut permission = json!({
            "canPublish": grant.can_publish,
            "canSubscribe": true,
            "canPublishData": grant.can_publish_data,
        });
        if let Some(sources) = &grant.can_publish_sources {
            let wire: Vec<String> = sources
                .iter()
                .map(|source| match source.as_str() {
                    "camera" => "CAMERA".to_string(),
                    "microphone" => "MICROPHONE".to_string(),
                    "screen_share" => "SCREEN_SHARE".to_string(),
                    "screen_share_audio" => "SCREEN_SHARE_AUDIO".to_string(),
                    other => other.to_uppercase(),
                })
                .collect();
            permission["canPublishSources"] = json!(wire);
        }
        self.twirp(
            room_id,
            "UpdateParticipant",
            json!({ "room": room_id, "identity": identity, "permission": permission }),
            now,
        )
        .await?;
        Ok(())
    }

    /// Mute every track a participant has published — the mute
    /// host action, resolved from the SFU's own participant list.
    pub async fn mute_participant(&self, room_id: &str, identity: &str, now: u64) -> AppResult<()> {
        let participants = self.list_participants(room_id, now).await?;
        let Some(participant) =
            participants.iter().find(|participant| participant.identity == identity)
        else {
            return Err(format!("'{identity}' is not in the meeting right now."));
        };
        for sid in &participant.track_sids {
            self.twirp(
                room_id,
                "MutePublishedTrack",
                json!({ "room": room_id, "identity": identity, "track_sid": sid, "muted": true }),
                now,
            )
            .await?;
        }
        Ok(())
    }

    /// Remove a participant from the live session.
    pub async fn remove_participant(
        &self,
        room_id: &str,
        identity: &str,
        now: u64,
    ) -> AppResult<()> {
        self.twirp(
            room_id,
            "RemoveParticipant",
            json!({ "room": room_id, "identity": identity }),
            now,
        )
        .await?;
        Ok(())
    }
}

/// One participant as the SFU reports them.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticipantInfo {
    pub identity: String,
    pub track_sids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    fn store(cap: u32) -> (tempfile::TempDir, MeetingStore) {
        let dir = tempdir().expect("tempdir");
        let store =
            MeetingStore::load_from_path(dir.path().join("meetings.json"), cap).expect("store");
        (dir, store)
    }

    #[test]
    fn create_validates_names_members_and_clamps_the_cap() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (_dir, store) = store(12);
        // An empty name and a long name both refuse.
        assert!(store
            .create_room(&accounts, "knight", "  ", &[], Placement::Hearth, false, None, None, 100)
            .is_err());
        assert!(store
            .create_room(
                &accounts,
                "knight",
                &"x".repeat(81),
                &[],
                Placement::Hearth,
                false,
                None,
                None,
                100
            )
            .is_err());
        // An unknown member refuses in plain words, naming them.
        let error = store
            .create_room(
                &accounts,
                "knight",
                "Tea",
                &["ghost".to_string()],
                Placement::Hearth,
                false,
                None,
                None,
                100,
            )
            .unwrap_err();
        assert!(error.contains("ghost"), "{error}");
        // Relay refuses plainly until M2.
        let error = store
            .create_room(&accounts, "knight", "Big", &[], Placement::Relay, false, None, None, 100)
            .unwrap_err();
        assert!(error.contains("Relay"), "{error}");
        // The cap clamps to the house cap; the host is a member
        // and stands on the stage from creation.
        let room = store
            .create_room(
                &accounts,
                "knight",
                "Tea",
                &["dame".to_string(), "dame".to_string(), "knight".to_string()],
                Placement::Hearth,
                true,
                Some(500),
                Some(99),
                100,
            )
            .unwrap();
        assert_eq!(room.cap, 12);
        assert_eq!(room.members, vec!["knight".to_string(), "dame".to_string()]);
        assert_eq!(room.host, "knight");
        assert_eq!(room.stage, vec!["knight".to_string()]);
        assert!(room.sealed, "hearth rooms are sealed by default");
        // The key is 32 random bytes, base64 — and never on the door.
        let key = B64.decode(room.e2ee_key.as_deref().expect("key")).expect("base64");
        assert_eq!(key.len(), 32);
        let door = door_json(&room, Some(0));
        assert!(door.get("e2ee_key").is_none(), "the door must not carry the key: {door}");
        assert!(!door.to_string().contains(room.e2ee_key.as_deref().unwrap()));
        let detail = detail_json(&room, None);
        assert!(detail.get("e2ee_key").is_none());
        assert_eq!(detail["present"], Value::Null, "unreachable SFU reads null, never a figure");
    }

    #[test]
    fn the_family_gate_holds_both_ways() {
        let dir = tempdir().expect("tempdir");
        let accounts = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        // A parent walks the door, then brings a child in born linked.
        let now = 1_800_000_000;
        accounts.seed_account("knight", now).expect("seed parent");
        accounts.mark_founding("knight", now).expect("founding");
        let code = accounts.issue_code("knight", now).expect("code");
        let ticket = accounts.begin_activation("knight", &code, now).expect("ticket");
        let pubkey = B64.encode([7_u8; 32]);
        accounts
            .complete_activation(&ticket, "correct horse battery", "k@example.com", &pubkey, None, now)
            .expect("activate parent");
        accounts.bring_in_child("knight", "kid", 2018, true, now + 10).expect("bring in");
        accounts.seed_account("stranger", now).expect("seed stranger");
        let (_dir, store) = store(12);
        // The kid may room with their linked parent…
        let room = store
            .create_room(
                &accounts,
                "kid",
                "Family tea",
                &["knight".to_string()],
                Placement::Hearth,
                false,
                None,
                None,
                200,
            )
            .expect("parent is inside the circle");
        assert_eq!(room.members.len(), 2);
        // …but never with a stranger.
        let error = store
            .create_room(
                &accounts,
                "kid",
                "Nope",
                &["stranger".to_string()],
                Placement::Hearth,
                false,
                None,
                None,
                200,
            )
            .unwrap_err();
        assert!(error.contains("family circle"), "{error}");
        // The gate function itself, as the join road consults it:
        // the parent (not family class) is ungated; the kid is not.
        family_gate(&accounts, "knight", &["stranger".to_string()]).expect("parent ungated");
        assert!(family_gate(&accounts, "kid", &["stranger".to_string()]).is_err());
        family_gate(&accounts, "kid", &["knight".to_string()]).expect("parent passes");
    }

    #[test]
    fn hands_keep_order_stage_caps_at_nine_and_posts_cap_at_500() {
        let names: Vec<String> = (0..12).map(|i| format!("m{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let (_adir, accounts) = accounts_with(&refs);
        let (_dir, store) = store(12);
        let room = store
            .create_room(
                &accounts,
                "m0",
                "Big table",
                &names[1..],
                Placement::Hearth,
                false,
                None,
                None,
                100,
            )
            .unwrap();
        // Hands queue in order; a re-raise is a no-op; lowering removes.
        store.set_hand(&room.id, "m3", true).unwrap();
        store.set_hand(&room.id, "m1", true).unwrap();
        store.set_hand(&room.id, "m3", true).unwrap();
        let view = store.room_for_member(&room.id, "m0").unwrap().unwrap();
        assert_eq!(view.hands, vec!["m3".to_string(), "m1".to_string()]);
        store.set_hand(&room.id, "m3", false).unwrap();
        let view = store.room_for_member(&room.id, "m0").unwrap().unwrap();
        assert_eq!(view.hands, vec!["m1".to_string()]);
        // A non-member's hand is the no-oracle refusal.
        assert!(store.set_hand(&room.id, "outsider", true).is_err());
        // The stage fills to 9 and no further (the host holds one).
        for name in &names[1..9] {
            store.apply_host_action(&room.id, "m0", "stage", name, 200).unwrap();
        }
        let view = store.room_for_member(&room.id, "m0").unwrap().unwrap();
        assert_eq!(view.stage.len(), 9);
        let error = store.apply_host_action(&room.id, "m0", "stage", "m9", 200).unwrap_err();
        assert!(error.contains("stage holds 9"), "{error}");
        // Posts cap at the last 500.
        for i in 0..505 {
            store.post(&room.id, "m1", &format!("word {i}"), 300 + i as u64).unwrap();
        }
        let view = store.room_for_member(&room.id, "m0").unwrap().unwrap();
        assert_eq!(view.posts.len(), 500);
        assert_eq!(view.posts[0].body, "word 5");
        // Over-long and empty posts refuse.
        assert!(store.post(&room.id, "m1", &"x".repeat(2001), 999).is_err());
        assert!(store.post(&room.id, "m1", "  ", 999).is_err());
    }

    #[test]
    fn host_actions_move_state_and_speak_in_the_thread() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store(12);
        let room = store
            .create_room(
                &accounts,
                "knight",
                "Tea",
                &["dame".to_string(), "sage".to_string()],
                Placement::Hearth,
                false,
                None,
                None,
                100,
            )
            .unwrap();
        // Only the host acts.
        assert!(store.apply_host_action(&room.id, "dame", "stage", "sage", 200).is_err());
        // Voice, then stage (which also clears a raised hand).
        store.set_hand(&room.id, "dame", true).unwrap();
        store.apply_host_action(&room.id, "knight", "voice", "dame", 210).unwrap();
        let view = store.apply_host_action(&room.id, "knight", "stage", "dame", 220).unwrap();
        assert!(view.stage.contains(&"dame".to_string()));
        assert!(view.hands.is_empty(), "staging clears the hand");
        assert!(view.posts.iter().any(|post| post.system
            && post.body == "knight raised dame to the stage"));
        assert!(view.posts.iter().any(|post| post.system
            && post.body == "knight gave dame the voice"));
        // Remove: out of the live standing, still a member.
        let view = store.apply_host_action(&room.id, "knight", "remove", "dame", 230).unwrap();
        assert!(!view.stage.contains(&"dame".to_string()));
        assert!(!view.voice.contains(&"dame".to_string()));
        assert!(view.members.contains(&"dame".to_string()), "a room is not a ban");
        // Pass the host: the role moves, the stage does not.
        let view = store.apply_host_action(&room.id, "knight", "pass_host", "sage", 240).unwrap();
        assert_eq!(view.host, "sage");
        assert_eq!(view.stage, vec!["knight".to_string()]);
        // Leave strips the leaver's standing; the host role stays.
        let view = store.leave(&room.id, "knight").unwrap();
        assert!(view.stage.is_empty());
        assert_eq!(view.host, "sage");
        // The whole ledger survives a reload.
        let reopened =
            MeetingStore::load_from_path(_dir.path().join("meetings.json"), 12).expect("reopen");
        let view = reopened.room_for_member(&room.id, "sage").unwrap().unwrap();
        assert_eq!(view.host, "sage");
        assert!(!view.posts.is_empty());
    }

    fn decode_segment(segment: &str) -> Value {
        let bytes = URL_SAFE_NO_PAD.decode(segment).expect("base64url");
        serde_json::from_slice(&bytes).expect("json")
    }

    fn verify_hs256(token: &str, secret: &str) -> (Value, Value) {
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        let input = format!("{}.{}", parts[0], parts[1]);
        assert_eq!(parts[2], sign_hs256(secret, &input), "the signature must verify");
        (decode_segment(parts[0]), decode_segment(parts[1]))
    }

    #[test]
    fn hmac_sha256_matches_rfc4231() {
        // Test case 1: key 0x0b × 20, data "Hi There".
        let out = hmac_sha256(&[0x0b_u8; 20], b"Hi There");
        let hex: String = out.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            hex,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // Test case 6: a key longer than the block is hashed first.
        let out = hmac_sha256(
            &[0xaa_u8; 131],
            b"Test Using Larger Than Block-Size Key - Hash Key First",
        );
        let hex: String = out.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            hex,
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn access_tokens_verify_and_pin_the_grant_shapes() {
        let livekit = LiveKit::new(
            "ws://127.0.0.1:7880".to_string(),
            "http://127.0.0.1:7880".to_string(),
            "APIkey".to_string(),
            "test-secret".to_string(),
        );
        let now = 1_800_000_000;
        // Stage: publishes everything, plus data.
        let token = livekit.access_token("room-1", "knight", &grant_for(true, false), now);
        let (header, claims) = verify_hs256(&token, "test-secret");
        assert_eq!(header["alg"], "HS256");
        assert_eq!(claims["iss"], "APIkey");
        assert_eq!(claims["sub"], "knight");
        assert_eq!(claims["exp"], now + 7200);
        let video = &claims["video"];
        assert_eq!(video["roomJoin"], true);
        assert_eq!(video["room"], "room-1");
        assert_eq!(video["canPublish"], true);
        assert_eq!(video["canSubscribe"], true);
        assert_eq!(video["canPublishData"], true);
        assert_eq!(
            video["canPublishSources"],
            json!(["camera", "microphone", "screen_share", "screen_share_audio"])
        );
        // Voice: microphone only, no data.
        let token = livekit.access_token("room-1", "dame", &grant_for(false, true), now);
        let (_, claims) = verify_hs256(&token, "test-secret");
        assert_eq!(claims["video"]["canPublish"], true);
        assert_eq!(claims["video"]["canPublishData"], false);
        assert_eq!(claims["video"]["canPublishSources"], json!(["microphone"]));
        // Floor: subscribe only, no sources named at all.
        let token = livekit.access_token("room-1", "sage", &grant_for(false, false), now);
        let (_, claims) = verify_hs256(&token, "test-secret");
        assert_eq!(claims["video"]["canPublish"], false);
        assert_eq!(claims["video"]["canSubscribe"], true);
        assert!(claims["video"].get("canPublishSources").is_none());
        // A wrong secret does not verify.
        let parts: Vec<&str> = token.split('.').collect();
        let input = format!("{}.{}", parts[0], parts[1]);
        assert_ne!(parts[2], sign_hs256("other-secret", &input));
    }

    /// A stub LiveKit Twirp server: answers ListParticipants with
    /// two souls (one carrying two tracks) and remembers every
    /// call — method, body, and the server token's roomAdmin
    /// claim — so the test can pin the wire shapes.
    #[tokio::test]
    async fn twirp_client_speaks_livekits_shapes_to_a_stub() {
        use std::sync::{Arc as StdArc, Mutex as StdMutex};
        type Calls = StdArc<StdMutex<Vec<(String, Value, String)>>>;
        let calls: Calls = StdArc::new(StdMutex::new(Vec::new()));
        #[derive(Clone)]
        struct Stub {
            calls: Calls,
        }
        async fn handle(
            axum::extract::State(stub): axum::extract::State<Stub>,
            axum::extract::Path(method): axum::extract::Path<String>,
            headers: axum::http::HeaderMap,
            axum::Json(body): axum::Json<Value>,
        ) -> axum::Json<Value> {
            let auth = headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("")
                .to_string();
            stub.calls.lock().unwrap().push((method.clone(), body, auth));
            if method == "ListParticipants" {
                return axum::Json(json!({
                    "participants": [
                        { "identity": "knight", "tracks": [{ "sid": "TR_1" }, { "sid": "TR_2" }] },
                        { "identity": "dame", "tracks": [] }
                    ]
                }));
            }
            axum::Json(json!({}))
        }
        let app = axum::Router::new()
            .route("/twirp/livekit.RoomService/{method}", axum::routing::post(handle))
            .with_state(Stub { calls: calls.clone() });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
        let address = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve stub");
        });
        let livekit = LiveKit::new(
            "ws://127.0.0.1:7880".to_string(),
            format!("http://{address}"),
            "APIkey".to_string(),
            "test-secret".to_string(),
        );
        let now = 1_800_000_000;
        let participants = livekit.list_participants("room-1", now).await.expect("list");
        assert_eq!(participants.len(), 2);
        assert_eq!(participants[0].identity, "knight");
        assert_eq!(participants[0].track_sids, vec!["TR_1".to_string(), "TR_2".to_string()]);
        livekit
            .update_permission("room-1", "dame", &grant_for(true, false), now)
            .await
            .expect("update");
        livekit.mute_participant("room-1", "knight", now).await.expect("mute");
        livekit.remove_participant("room-1", "dame", now).await.expect("remove");
        let calls = calls.lock().unwrap().clone();
        let methods: Vec<&str> = calls.iter().map(|(method, _, _)| method.as_str()).collect();
        assert_eq!(
            methods,
            vec![
                "ListParticipants",
                "UpdateParticipant",
                "ListParticipants",
                "MutePublishedTrack",
                "MutePublishedTrack",
                "RemoveParticipant"
            ]
        );
        // The update carried the stage permission in Twirp's enum spelling.
        let update = &calls[1].1;
        assert_eq!(update["room"], "room-1");
        assert_eq!(update["identity"], "dame");
        assert_eq!(update["permission"]["canPublish"], true);
        assert_eq!(
            update["permission"]["canPublishSources"],
            json!(["CAMERA", "MICROPHONE", "SCREEN_SHARE", "SCREEN_SHARE_AUDIO"])
        );
        // Both published tracks were muted, by sid.
        assert_eq!(calls[3].1["track_sid"], "TR_1");
        assert_eq!(calls[3].1["muted"], true);
        assert_eq!(calls[4].1["track_sid"], "TR_2");
        // Every call rode a server token claiming roomAdmin for the room.
        for (_, _, auth) in &calls {
            let token = auth.strip_prefix("Bearer ").expect("bearer");
            let (_, claims) = verify_hs256(token, "test-secret");
            assert_eq!(claims["sub"], "macksie-core");
            assert_eq!(claims["video"]["roomAdmin"], true);
            assert_eq!(claims["video"]["room"], "room-1");
        }
    }
}
