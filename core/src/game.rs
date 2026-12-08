//! THE FIELD — the GPS game (GPS-GAME.md): Waystones, the
//! Rendezvous, and the Bloom. Three small games that share one
//! law: **the game never learns where a member has been** — only
//! where they chose to stand (a stone, a deliberate placement),
//! whom they chose to meet (a rendezvous, whose fixes live in
//! memory only and are wiped the moment it ends), and that
//! *someone* walked a street (the Bloom, anonymous tokens in
//! ~100 m cells, no account attached).
//!
//! The Sentry consent law binds the place-games: planting,
//! opening, and rendezvous fixes all require the member's
//! sharing flag to stand in `crate::location` — the routes
//! check it, and this store never holds a position it was not
//! offered under that flag. A rendezvous fix is held in memory
//! only, latest per member, inside a session that is dropped
//! whole when it ends; there is no file it could be written to.
//!
//! Files: `game-stones.json` (stones standing + the gift
//! records; a taken or faded stone's coordinates are dropped
//! from its record — the gift is remembered, the spot is not)
//! and `game-bloom.json` (cells → anonymous tokens → last day
//! seen; nothing else exists in the file). Both 0600 through
//! the atomic private-file helper.

use crate::{
    error::AppResult,
    location::Position,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const STONES_FILE: &str = "game-stones.json";
pub const BLOOM_FILE: &str = "game-bloom.json";

/// Stones a member carries: planting takes one out of the
/// pouch; an opening or a fade puts it back.
pub const POUCH: usize = 3;
/// The stand a planter must attest before a stone may be
/// planted: three minutes at the spot (client-attested, like
/// the Road's traffic probes — the store refuses a shorter
/// claim rather than pretend it can see the past).
pub const MIN_DWELL_SECONDS: u64 = 180;
/// A stone opens only for a member standing this close.
pub const OPEN_RADIUS_M: f64 = 33.0;
/// A stone stands 33 days, then fades.
pub const STONE_LIFE_SECONDS: u64 = 33 * 86_400;
/// A faded, unopened record is pruned this long after its fade.
pub const FADED_PRUNE_SECONDS: u64 = 33 * 86_400;
/// The note's bound — the knock's bound, the house's usual
/// size for a spoken gift.
pub const NOTE_MAX_CHARS: usize = 600;
/// The widest "near" a member may ask for.
pub const NEAR_MAX_RADIUS_M: f64 = 10_000.0;
/// The rendezvous window, and the life of an unanswered ask.
pub const RENDEZVOUS_SECONDS: u64 = 33 * 60;
/// A partner fix older than this is stale: the compass waits
/// rather than point with an old step.
pub const FIX_FRESH_SECONDS: u64 = 45;
/// A cell blooms at this many distinct anonymous tokens.
pub const BLOOM_MIN_DISTINCT: usize = 3;
/// A token counts toward a bloom for this many days.
pub const BLOOM_WINDOW_DAYS: u64 = 33;
/// The store's bound per cell; past it the oldest tokens go.
pub const BLOOM_MAX_TOKENS_PER_CELL: usize = 999;
/// The Bloom intake bound — the probes' global bound, shared
/// discipline for a credential-free road.
pub const BLOOM_MAX_PER_MINUTE: u32 = 240;

// ----- geometry (pure; the app carries the same shapes) -----

/// Great-circle distance in metres.
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0_f64;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// Initial bearing from the first point to the second, in
/// degrees clockwise from north, 0..360.
pub fn bearing_deg(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dl = (lon2 - lon1).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

fn quantize_bearing(bearing: f64, step: f64) -> f64 {
    ((bearing / step).round() * step) % 360.0
}

/// The Rendezvous fog (GPS-GAME.md §2): given the true distance
/// and bearing, what the compass may say. Far is vague on
/// purpose; the fog sharpens as the two close. Returns
/// (bearing to show, band words, distance to show — `None`
/// where the band speaks without a number).
pub fn fog(distance_m: f64, bearing: f64) -> (f64, &'static str, Option<u64>) {
    if distance_m >= 1000.0 {
        (quantize_bearing(bearing, 45.0), "a kilometre or more", None)
    } else if distance_m >= 300.0 {
        (
            quantize_bearing(bearing, 22.5),
            "a good walk",
            Some(((distance_m / 100.0).round() * 100.0) as u64),
        )
    } else if distance_m >= 100.0 {
        (
            quantize_bearing(bearing, 11.25),
            "a short walk",
            Some(((distance_m / 50.0).round() * 50.0) as u64),
        )
    } else if distance_m >= 25.0 {
        (
            quantize_bearing(bearing, 5.625),
            "close",
            Some(((distance_m / 10.0).round() * 10.0) as u64),
        )
    } else {
        (bearing, "here", None)
    }
}

// ----- errors -----

/// Why the game refused. Every variant carries plain words for
/// the member; the routes map `NotSharing` to 403 (the location
/// store's precedent) and the rest to 400, except the Bloom
/// rate bound, which is 429 like the probes'.
#[derive(Debug, PartialEq)]
pub enum GameError {
    NotSharing,
    Refused(String),
    RateLimited(String),
    Store(String),
}

impl std::fmt::Display for GameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameError::NotSharing => {
                write!(f, "Sharing is off — the Field opens only while you share.")
            }
            GameError::Refused(why) | GameError::RateLimited(why) | GameError::Store(why) => {
                write!(f, "{why}")
            }
        }
    }
}

type GameResult<T> = Result<T, GameError>;

// ----- waystones -----

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stone {
    pub id: String,
    pub planter: String,
    /// "time" | "talent" | "treasure" — the door's three gifts.
    pub kind: String,
    pub note: String,
    /// The spot — present only while the stone stands. A taken
    /// or faded stone's record drops its coordinates: the gift
    /// is remembered, the spot is not.
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    pub planted_at: u64,
    pub expires_at: u64,
    pub dwell_seconds: u64,
    /// "standing" | "opened" | "faded"
    pub state: String,
    #[serde(default)]
    pub opened_by: Option<String>,
    #[serde(default)]
    pub opened_at: Option<u64>,
    #[serde(default)]
    pub faded_at: Option<u64>,
}

impl Stone {
    fn standing(&self, now: u64) -> bool {
        self.state == "standing" && now < self.expires_at
    }
}

/// A standing stone as the near map may show it: kind, age,
/// distance — never the note, never the planter's name.
#[derive(Clone, Debug, Serialize)]
pub struct StoneNear {
    pub id: String,
    pub kind: String,
    pub lat: f64,
    pub lon: f64,
    pub planted_at: u64,
    pub expires_at: u64,
    pub mine: bool,
    pub distance_m: f64,
}

#[derive(Default, Serialize, Deserialize)]
struct StoneData {
    #[serde(default)]
    stones: Vec<Stone>,
}

// ----- the rendezvous (memory only — never serialized) -----

struct RvAsk {
    from: String,
    to: String,
    expires_at: u64,
}

struct RvSession {
    a: String,
    b: String,
    ends_at: u64,
    fix_a: Option<Position>,
    fix_b: Option<Position>,
}

impl RvSession {
    fn involves(&self, member: &str) -> bool {
        self.a == member || self.b == member
    }
    fn partner_of(&self, member: &str) -> &str {
        if self.a == member { &self.b } else { &self.a }
    }
    fn fix_of(&self, member: &str) -> Option<Position> {
        if self.a == member {
            self.fix_a
        } else {
            self.fix_b
        }
    }
    fn set_fix(&mut self, member: &str, fix: Position) {
        if self.a == member {
            self.fix_a = Some(fix);
        } else {
            self.fix_b = Some(fix);
        }
    }
}

#[derive(Default)]
struct RendezvousState {
    asks: Vec<RvAsk>,
    sessions: Vec<RvSession>,
    /// One-read courtesy flags: a member whose meeting ended
    /// under them learns it exactly once. Volatile by design —
    /// a restart forgets even this.
    ended: BTreeMap<String, String>,
}

/// The member's rendezvous standing, as their room reads it.
#[derive(Clone, Debug, Serialize)]
pub struct RvView {
    /// "none" | "asked_out" | "asked_in" | "together"
    pub standing: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<u64>,
    /// "left" | "window" — present on exactly one read after a
    /// meeting ends under the member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compass: Option<Compass>,
}

/// What the compass may say: a fogged bearing, a band in
/// words, a distance where the band allows one — and whose
/// step the compass is waiting for, when it waits. While it
/// waits, there is no bearing: the compass does not point
/// with a stale step.
#[derive(Clone, Debug, Serialize)]
pub struct Compass {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bearing_deg: Option<f64>,
    pub band: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<u64>,
    pub own_fresh: bool,
    pub partner_fresh: bool,
}

/// The member's own standing among the stones: stones left in
/// the pouch, stones standing, gifts planted (their records —
/// an opened one names its opener), gifts received (signed by
/// their planters). Gift records carry no coordinates.
#[derive(Clone, Debug, Serialize)]
pub struct MineView {
    pub pouch: usize,
    pub standing: Vec<Stone>,
    pub planted: Vec<Stone>,
    pub received: Vec<Stone>,
}

// ----- the bloom -----

#[derive(Default, Serialize, Deserialize)]
struct BloomData {
    /// "<ilat>,<ilon>" → token → last day seen (unix days).
    #[serde(default)]
    cells: BTreeMap<String, BTreeMap<String, u64>>,
}

fn cell_key(cell: (i64, i64)) -> String {
    format!("{},{}", cell.0, cell.1)
}

fn cell_center(cell: (i64, i64)) -> (f64, f64) {
    (
        (cell.0 as f64 + 0.5) / 1000.0,
        (cell.1 as f64 + 0.5) / 1000.0,
    )
}

fn token_shape(token: &str) -> bool {
    token.len() == 64
        && token
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

// ----- the store -----

pub struct GameStore {
    stones_path: PathBuf,
    bloom_path: PathBuf,
    stones: Mutex<StoneData>,
    bloom: Mutex<BloomData>,
    rendezvous: Mutex<RendezvousState>,
    intake: Mutex<(u64, u32)>,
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

pub fn load_game_store(base_dir: Option<&Path>) -> AppResult<GameStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    let stones_path = dir.join(STONES_FILE);
    let bloom_path = dir.join(BLOOM_FILE);
    let stones: StoneData = load_json(&stones_path, "the waystone store")?;
    let bloom: BloomData = load_json(&bloom_path, "the bloom store")?;
    Ok(GameStore {
        stones_path,
        bloom_path,
        stones: Mutex::new(stones),
        bloom: Mutex::new(bloom),
        rendezvous: Mutex::new(RendezvousState::default()),
        intake: Mutex::new((0, 0)),
    })
}

impl GameStore {
    fn save_stones(&self, data: &StoneData) -> GameResult<()> {
        let text = serde_json::to_string_pretty(data).map_err(|error| {
            GameError::Store(format!("Could not serialize the stones: {error}"))
        })?;
        write_private_file_atomic(&self.stones_path, format!("{text}\n")).map_err(GameError::Store)
    }

    fn save_bloom(&self, data: &BloomData) -> GameResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| GameError::Store(format!("Could not serialize the bloom: {error}")))?;
        write_private_file_atomic(&self.bloom_path, format!("{text}\n")).map_err(GameError::Store)
    }

    /// The fade sweep: a standing stone past its 33 days fades
    /// (coordinates dropped in the same write), and a faded,
    /// unopened record a further 33 days old is pruned. Runs
    /// inside every stone read and write so the law holds
    /// without a janitor process.
    fn sweep_stones(data: &mut StoneData, now: u64) -> bool {
        let mut changed = false;
        for stone in data.stones.iter_mut() {
            if stone.state == "standing" && now >= stone.expires_at {
                stone.state = "faded".to_string();
                stone.faded_at = Some(now);
                stone.lat = None;
                stone.lon = None;
                changed = true;
            }
        }
        let before = data.stones.len();
        data.stones.retain(|stone| {
            !matches!(stone.state.as_str(), "faded")
                || stone
                    .faded_at
                    .map(|faded| now < faded + FADED_PRUNE_SECONDS)
                    .unwrap_or(true)
        });
        changed || data.stones.len() != before
    }

    /// Plant a stone. The caller (the route) has already
    /// checked the Sentry flag and the family mark; the store
    /// keeps the game's own law: kind, note, dwell, pouch.
    pub fn plant(
        &self,
        planter: &str,
        kind: &str,
        note: &str,
        position: Position,
        dwell_seconds: u64,
        now: u64,
    ) -> GameResult<Stone> {
        if !matches!(kind, "time" | "talent" | "treasure") {
            return Err(GameError::Refused(
                "A stone carries one of the three gifts: time, talent, or treasure.".to_string(),
            ));
        }
        let note = note.trim();
        if note.is_empty() {
            return Err(GameError::Refused(
                "A stone with no words is just a rock. Write the gift down.".to_string(),
            ));
        }
        if note.chars().count() > NOTE_MAX_CHARS {
            return Err(GameError::Refused(format!(
                "The note is too long — a stone carries at most {NOTE_MAX_CHARS} characters."
            )));
        }
        if dwell_seconds < MIN_DWELL_SECONDS {
            return Err(GameError::Refused(
                "You have not stood here long enough — a stone asks three minutes of standing."
                    .to_string(),
            ));
        }
        position.validate().map_err(|why| GameError::Refused(why))?;
        let mut data = self.stones.lock().expect("game stones lock");
        Self::sweep_stones(&mut data, now);
        let standing = data
            .stones
            .iter()
            .filter(|stone| stone.planter == planter && stone.standing(now))
            .count();
        if standing >= POUCH {
            return Err(GameError::Refused(
                "Your pouch is empty — all three of your stones stand in the world. One must be opened or fade before you plant another.".to_string(),
            ));
        }
        let stone = Stone {
            id: uuid::Uuid::new_v4().to_string(),
            planter: planter.to_string(),
            kind: kind.to_string(),
            note: note.to_string(),
            lat: Some(position.lat),
            lon: Some(position.lon),
            planted_at: now,
            expires_at: now + STONE_LIFE_SECONDS,
            dwell_seconds,
            state: "standing".to_string(),
            opened_by: None,
            opened_at: None,
            faded_at: None,
        };
        data.stones.push(stone.clone());
        self.save_stones(&data)?;
        Ok(stone)
    }

    /// Standing stones near a place, as the map may show them.
    pub fn near(
        &self,
        viewer: &str,
        lat: f64,
        lon: f64,
        radius_m: f64,
        now: u64,
    ) -> GameResult<Vec<StoneNear>> {
        if !(0.0..=NEAR_MAX_RADIUS_M).contains(&radius_m) || !radius_m.is_finite() {
            return Err(GameError::Refused(
                "That is too wide a look — the Field shows at most ten kilometres.".to_string(),
            ));
        }
        Position {
            lat,
            lon,
            accuracy_m: 1.0,
            at: now,
        }
        .validate()
        .map_err(|why| GameError::Refused(why))?;
        let mut data = self.stones.lock().expect("game stones lock");
        if Self::sweep_stones(&mut data, now) {
            self.save_stones(&data)?;
        }
        let mut found: Vec<StoneNear> = data
            .stones
            .iter()
            .filter(|stone| stone.standing(now))
            .filter_map(|stone| {
                let (slat, slon) = (stone.lat?, stone.lon?);
                let distance = haversine_m(lat, lon, slat, slon);
                if distance <= radius_m {
                    Some(StoneNear {
                        id: stone.id.clone(),
                        kind: stone.kind.clone(),
                        lat: slat,
                        lon: slon,
                        planted_at: stone.planted_at,
                        expires_at: stone.expires_at,
                        mine: stone.planter == viewer,
                        distance_m: distance,
                    })
                } else {
                    None
                }
            })
            .collect();
        found.sort_by(|a, b| a.distance_m.total_cmp(&b.distance_m));
        Ok(found)
    }

    /// Open a stone: the opener stands within 33 m, is not the
    /// planter, and the stone still stands. The offered fix is
    /// used for the check and never stored. On success the
    /// stone leaves the map and its record drops its
    /// coordinates — the signed gift is what remains.
    pub fn open(&self, id: &str, opener: &str, fix: Position, now: u64) -> GameResult<Stone> {
        fix.validate().map_err(|why| GameError::Refused(why))?;
        let mut data = self.stones.lock().expect("game stones lock");
        Self::sweep_stones(&mut data, now);
        let Some(index) = data.stones.iter().position(|stone| stone.id == id) else {
            return Err(GameError::Refused(
                "No such stone stands — it may have been opened or faded.".to_string(),
            ));
        };
        let stone = &data.stones[index];
        if !stone.standing(now) {
            return Err(GameError::Refused(
                "That stone no longer stands — it was opened or has faded.".to_string(),
            ));
        }
        if stone.planter == opener {
            return Err(GameError::Refused(
                "Your own stone is not yours to open — a gift waits for another's hands."
                    .to_string(),
            ));
        }
        let (slat, slon) = (stone.lat.unwrap_or(0.0), stone.lon.unwrap_or(0.0));
        let distance = haversine_m(fix.lat, fix.lon, slat, slon);
        if distance > OPEN_RADIUS_M {
            return Err(GameError::Refused(format!(
                "You are too far from the stone — {} m away. A stone opens within 33 paces.",
                distance.round() as u64
            )));
        }
        let stone = &mut data.stones[index];
        stone.state = "opened".to_string();
        stone.opened_by = Some(opener.to_string());
        stone.opened_at = Some(now);
        stone.lat = None;
        stone.lon = None;
        let opened = stone.clone();
        self.save_stones(&data)?;
        Ok(opened)
    }

    /// The member's own standing in the Field (see
    /// [`MineView`]).
    pub fn mine(&self, member: &str, now: u64) -> GameResult<MineView> {
        let mut data = self.stones.lock().expect("game stones lock");
        if Self::sweep_stones(&mut data, now) {
            self.save_stones(&data)?;
        }
        let standing: Vec<Stone> = data
            .stones
            .iter()
            .filter(|stone| stone.planter == member && stone.standing(now))
            .cloned()
            .collect();
        let planted: Vec<Stone> = data
            .stones
            .iter()
            .filter(|stone| stone.planter == member && !stone.standing(now))
            .cloned()
            .collect();
        let received: Vec<Stone> = data
            .stones
            .iter()
            .filter(|stone| stone.opened_by.as_deref() == Some(member))
            .cloned()
            .collect();
        Ok(MineView {
            pouch: POUCH - standing.len(),
            standing,
            planted,
            received,
        })
    }

    // ----- the rendezvous -----

    fn rv_sweep(state: &mut RendezvousState, now: u64) {
        state.asks.retain(|ask| now < ask.expires_at);
        let mut ended_sessions = Vec::new();
        state.sessions.retain(|session| {
            if now >= session.ends_at {
                ended_sessions.push((session.a.clone(), session.b.clone()));
                false
            } else {
                true
            }
        });
        for (a, b) in ended_sessions {
            state.ended.insert(a, "window".to_string());
            state.ended.insert(b, "window".to_string());
        }
    }

    fn rv_involved(state: &RendezvousState, member: &str) -> bool {
        state
            .asks
            .iter()
            .any(|ask| ask.from == member || ask.to == member)
            || state.sessions.iter().any(|s| s.involves(member))
    }

    /// Ask a member to meet. One standing involvement each —
    /// an ask out, an ask in, or a window, never two.
    pub fn rv_ask(&self, from: &str, to: &str, now: u64) -> GameResult<()> {
        if from == to {
            return Err(GameError::Refused(
                "You cannot ask yourself to meet.".to_string(),
            ));
        }
        let mut state = self.rendezvous.lock().expect("rendezvous lock");
        Self::rv_sweep(&mut state, now);
        if Self::rv_involved(&state, from) {
            return Err(GameError::Refused(
                "You already have a meeting standing — finish it or leave it first.".to_string(),
            ));
        }
        if Self::rv_involved(&state, to) {
            return Err(GameError::Refused(
                "They already have a meeting standing — wait until it ends.".to_string(),
            ));
        }
        state.asks.push(RvAsk {
            from: from.to_string(),
            to: to.to_string(),
            expires_at: now + RENDEZVOUS_SECONDS,
        });
        Ok(())
    }

    /// Answer a standing ask. YES opens the window; NO clears
    /// the ask quietly. Returns the partner's name.
    pub fn rv_answer(&self, member: &str, yes: bool, now: u64) -> GameResult<String> {
        let mut state = self.rendezvous.lock().expect("rendezvous lock");
        Self::rv_sweep(&mut state, now);
        let Some(index) = state.asks.iter().position(|ask| ask.to == member) else {
            return Err(GameError::Refused(
                "No one is asking you to meet right now.".to_string(),
            ));
        };
        let ask = state.asks.remove(index);
        if yes {
            state.sessions.push(RvSession {
                a: ask.from.clone(),
                b: member.to_string(),
                ends_at: now + RENDEZVOUS_SECONDS,
                fix_a: None,
                fix_b: None,
            });
        }
        Ok(ask.from)
    }

    /// Offer a fix inside the window. Memory only, latest only.
    pub fn rv_fix(&self, member: &str, fix: Position, now: u64) -> GameResult<()> {
        fix.validate().map_err(|why| GameError::Refused(why))?;
        let mut state = self.rendezvous.lock().expect("rendezvous lock");
        Self::rv_sweep(&mut state, now);
        let Some(session) = state
            .sessions
            .iter_mut()
            .find(|session| session.involves(member))
        else {
            return Err(GameError::Refused(
                "You are not in a meeting — there is no compass to feed.".to_string(),
            ));
        };
        session.set_fix(member, fix);
        Ok(())
    }

    /// Leave: the session is dropped whole, now. An ask
    /// standing either way is withdrawn silently. Returns true
    /// when a session ended (the caller knocks nobody — the
    /// partner learns it on their next read, once).
    pub fn rv_leave(&self, member: &str, now: u64) -> bool {
        let mut state = self.rendezvous.lock().expect("rendezvous lock");
        Self::rv_sweep(&mut state, now);
        state
            .asks
            .retain(|ask| ask.from != member && ask.to != member);
        if let Some(index) = state
            .sessions
            .iter()
            .position(|session| session.involves(member))
        {
            let session = state.sessions.remove(index);
            let partner = session.partner_of(member).to_string();
            state.ended.insert(partner, "left".to_string());
            true
        } else {
            false
        }
    }

    /// The member's rendezvous standing + compass. Reading is
    /// the one mutating act: an `ended` flag is delivered
    /// exactly once, and expired things are swept.
    pub fn rv_state(&self, member: &str, now: u64) -> RvView {
        let mut state = self.rendezvous.lock().expect("rendezvous lock");
        Self::rv_sweep(&mut state, now);
        let ended = state.ended.remove(member);
        if let Some(session) = state.sessions.iter().find(|s| s.involves(member)) {
            let partner = session.partner_of(member).to_string();
            let own_fix = session.fix_of(member);
            let partner_fix = session.fix_of(&partner);
            let fresh = |fix: Option<Position>| {
                fix.map(|f| now.saturating_sub(f.at) <= FIX_FRESH_SECONDS)
                    .unwrap_or(false)
            };
            let compass = match (own_fix, partner_fix) {
                (Some(own), Some(theirs)) if fresh(Some(own)) && fresh(Some(theirs)) => {
                    let distance = haversine_m(own.lat, own.lon, theirs.lat, theirs.lon);
                    let bearing = bearing_deg(own.lat, own.lon, theirs.lat, theirs.lon);
                    let (shown_bearing, band, shown_distance) = fog(distance, bearing);
                    Some(Compass {
                        bearing_deg: Some(shown_bearing),
                        band: band.to_string(),
                        distance_m: shown_distance,
                        own_fresh: true,
                        partner_fresh: true,
                    })
                }
                _ => Some(Compass {
                    bearing_deg: None,
                    band: "waiting".to_string(),
                    distance_m: None,
                    own_fresh: fresh(own_fix),
                    partner_fresh: fresh(partner_fix),
                }),
            };
            return RvView {
                standing: "together".to_string(),
                partner: Some(partner),
                expires_at: None,
                ends_at: Some(session.ends_at),
                ended,
                compass,
            };
        }
        if let Some(ask) = state.asks.iter().find(|ask| ask.from == member) {
            return RvView {
                standing: "asked_out".to_string(),
                partner: Some(ask.to.clone()),
                expires_at: Some(ask.expires_at),
                ends_at: None,
                ended,
                compass: None,
            };
        }
        if let Some(ask) = state.asks.iter().find(|ask| ask.to == member) {
            return RvView {
                standing: "asked_in".to_string(),
                partner: Some(ask.from.clone()),
                expires_at: Some(ask.expires_at),
                ends_at: None,
                ended,
                compass: None,
            };
        }
        RvView {
            standing: "none".to_string(),
            partner: None,
            expires_at: None,
            ends_at: None,
            ended,
            compass: None,
        }
    }

    // ----- the bloom -----

    /// Take one anonymous contribution: a cell and a token.
    /// Nothing in either can name a member — the token is the
    /// phone's own hash of its secret with the cell, and the
    /// Core keeps it beside the cell's other tokens and a day,
    /// nothing more.
    pub fn bloom_contribute(&self, cell: (i64, i64), token: &str, now: u64) -> GameResult<()> {
        if !(-90_000..=90_000).contains(&cell.0) || !(-180_000..=180_000).contains(&cell.1) {
            return Err(GameError::Refused(
                "That cell is not on this Earth.".to_string(),
            ));
        }
        if !token_shape(token) {
            return Err(GameError::Refused(
                "That token is not the shape of a bloom token.".to_string(),
            ));
        }
        {
            let minute = now / 60;
            let mut intake = self.intake.lock().expect("bloom intake lock");
            if intake.0 != minute {
                intake.0 = minute;
                intake.1 = 0;
            }
            if intake.1 >= BLOOM_MAX_PER_MINUTE {
                return Err(GameError::RateLimited(
                    "The Bloom is drinking too fast this minute — walk on, it will catch up."
                        .to_string(),
                ));
            }
            intake.1 += 1;
        }
        let day = now / 86_400;
        let mut data = self.bloom.lock().expect("bloom lock");
        let entry = data.cells.entry(cell_key(cell)).or_default();
        // Prune this cell's stale tokens on the way in.
        entry.retain(|_, last| day.saturating_sub(*last) < BLOOM_WINDOW_DAYS);
        if !entry.contains_key(token) && entry.len() >= BLOOM_MAX_TOKENS_PER_CELL {
            // The cell is full of strangers; the oldest go.
            if let Some(oldest) = entry
                .iter()
                .min_by_key(|(_, last)| **last)
                .map(|(token, _)| token.clone())
            {
                entry.remove(&oldest);
            }
        }
        entry.insert(token.to_string(), day);
        self.save_bloom(&data)
    }

    /// Flowers near a place: centres of cells where at least
    /// BLOOM_MIN_DISTINCT distinct tokens stand within the
    /// window. Below k, a cell is simply absent.
    pub fn bloom_flowers(
        &self,
        lat: f64,
        lon: f64,
        radius_m: f64,
        now: u64,
    ) -> GameResult<Vec<(f64, f64)>> {
        if !(0.0..=NEAR_MAX_RADIUS_M).contains(&radius_m) || !radius_m.is_finite() {
            return Err(GameError::Refused(
                "That is too wide a look — the Field shows at most ten kilometres.".to_string(),
            ));
        }
        Position {
            lat,
            lon,
            accuracy_m: 1.0,
            at: now,
        }
        .validate()
        .map_err(|why| GameError::Refused(why))?;
        let day = now / 86_400;
        let data = self.bloom.lock().expect("bloom lock");
        let mut flowers = Vec::new();
        for (key, tokens) in data.cells.iter() {
            let fresh = tokens
                .values()
                .filter(|last| day.saturating_sub(**last) < BLOOM_WINDOW_DAYS)
                .count();
            if fresh < BLOOM_MIN_DISTINCT {
                continue;
            }
            let mut parts = key.split(',');
            let cell = (
                parts
                    .next()
                    .and_then(|p| p.parse::<i64>().ok())
                    .unwrap_or(0),
                parts
                    .next()
                    .and_then(|p| p.parse::<i64>().ok())
                    .unwrap_or(0),
            );
            let (clat, clon) = cell_center(cell);
            if haversine_m(lat, lon, clat, clon) <= radius_m {
                flowers.push((clat, clon));
            }
        }
        Ok(flowers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn store() -> (TempDir, GameStore) {
        let dir = TempDir::new().expect("tempdir");
        let store = load_game_store(Some(dir.path())).expect("store");
        (dir, store)
    }

    fn fix(lat: f64, lon: f64, at: u64) -> Position {
        Position {
            lat,
            lon,
            accuracy_m: 8.0,
            at,
        }
    }

    const HOME: (f64, f64) = (30.7626, -86.5709);

    #[test]
    fn geometry_is_honest() {
        // ~111 m per 0.001° of latitude; bearing north = 0.
        let d = haversine_m(HOME.0, HOME.1, HOME.0 + 0.001, HOME.1);
        assert!((105.0..118.0).contains(&d), "0.001° lat ≈ 111 m, got {d}");
        let b = bearing_deg(HOME.0, HOME.1, HOME.0 + 0.001, HOME.1);
        assert!(b < 0.01 || b > 359.99, "due north, got {b}");
        let b = bearing_deg(HOME.0, HOME.1, HOME.0, HOME.1 + 0.001);
        assert!((89.0..91.0).contains(&b), "roughly east, got {b}");
    }

    #[test]
    fn fog_sharpens_on_its_boundaries() {
        // ≥1000: 45° steps, no number.
        let (b, band, dist) = fog(1500.0, 100.0);
        assert_eq!(b, 90.0);
        assert_eq!(band, "a kilometre or more");
        assert_eq!(dist, None);
        // 300–1000: 22.5° steps, nearest 100.
        let (b, band, dist) = fog(500.0, 100.0);
        assert_eq!(b, 90.0);
        assert_eq!(band, "a good walk");
        assert_eq!(dist, Some(500));
        // 100–300: 11.25°, nearest 50.
        let (b, _, dist) = fog(210.0, 100.0);
        assert_eq!(b, 101.25);
        assert_eq!(dist, Some(200));
        // 25–100: 5.625°, nearest 10.
        let (_, band, dist) = fog(60.0, 100.0);
        assert_eq!(band, "close");
        assert_eq!(dist, Some(60));
        // <25: exact bearing, "here", no number.
        let (b, band, dist) = fog(10.0, 123.0);
        assert_eq!(b, 123.0);
        assert_eq!(band, "here");
        assert_eq!(dist, None);
        // The exact boundary belongs to the sharper band below.
        let (_, band, _) = fog(999.9, 0.0);
        assert_eq!(band, "a good walk");
        let (_, band, _) = fog(1000.0, 0.0);
        assert_eq!(band, "a kilometre or more");
    }

    #[test]
    fn plant_keeps_the_games_law() {
        let (_dir, store) = store();
        let now = 1_000_000;
        // Short dwell refused.
        assert!(matches!(
            store.plant(
                "knight",
                "time",
                "an hour of my hands",
                fix(HOME.0, HOME.1, now),
                60,
                now
            ),
            Err(GameError::Refused(_))
        ));
        // Bad kind refused.
        assert!(matches!(
            store.plant(
                "knight",
                "gold",
                "shiny",
                fix(HOME.0, HOME.1, now),
                200,
                now
            ),
            Err(GameError::Refused(_))
        ));
        // Empty note refused.
        assert!(matches!(
            store.plant("knight", "time", "  ", fix(HOME.0, HOME.1, now), 200, now),
            Err(GameError::Refused(_))
        ));
        // Three stand; the fourth finds an empty pouch.
        for i in 0..3 {
            store
                .plant(
                    "knight",
                    "talent",
                    &format!("gift {i}"),
                    fix(HOME.0 + 0.001 * i as f64, HOME.1, now),
                    200,
                    now,
                )
                .expect("plant");
        }
        assert!(matches!(
            store.plant(
                "knight",
                "time",
                "one too many",
                fix(HOME.0, HOME.1, now),
                200,
                now
            ),
            Err(GameError::Refused(_))
        ));
        let view = store.mine("knight", now).expect("mine");
        assert_eq!(view.pouch, 0);
        assert_eq!(view.standing.len(), 3);
    }

    #[test]
    fn a_stone_fades_and_the_pouch_fills_again() {
        let (_dir, store) = store();
        let now = 1_000_000;
        store
            .plant(
                "knight",
                "time",
                "an hour",
                fix(HOME.0, HOME.1, now),
                200,
                now,
            )
            .expect("plant");
        let later = now + STONE_LIFE_SECONDS + 1;
        let view = store.mine("knight", later).expect("mine");
        assert_eq!(view.pouch, 3);
        assert!(view.standing.is_empty());
        assert_eq!(view.planted.len(), 1);
        assert_eq!(view.planted[0].state, "faded");
        // The faded record holds no coordinates.
        assert_eq!(view.planted[0].lat, None);
        // And the near map no longer shows it.
        let near = store
            .near("dame", HOME.0, HOME.1, 1000.0, later)
            .expect("near");
        assert!(near.is_empty());
    }

    #[test]
    fn opening_needs_33_paces_and_another_hand() {
        let (_dir, store) = store();
        let now = 1_000_000;
        let stone = store
            .plant(
                "knight",
                "treasure",
                "three dollars' worth of pie",
                fix(HOME.0, HOME.1, now),
                200,
                now,
            )
            .expect("plant");
        // The planter cannot open their own stone.
        assert!(matches!(
            store.open(&stone.id, "knight", fix(HOME.0, HOME.1, now), now),
            Err(GameError::Refused(_))
        ));
        // ~55 m north: too far.
        let far = fix(HOME.0 + 0.0005, HOME.1, now);
        assert!(matches!(
            store.open(&stone.id, "dame", far, now),
            Err(GameError::Refused(_))
        ));
        // ~22 m north: within 33 paces — the gift passes.
        let near_fix = fix(HOME.0 + 0.0002, HOME.1, now);
        let opened = store.open(&stone.id, "dame", near_fix, now).expect("open");
        assert_eq!(opened.state, "opened");
        assert_eq!(opened.opened_by.as_deref(), Some("dame"));
        assert_eq!(opened.planter, "knight");
        // The record holds no coordinates; a second opening fails.
        assert_eq!(opened.lat, None);
        assert!(matches!(
            store.open(&stone.id, "mabel", near_fix, now),
            Err(GameError::Refused(_))
        ));
        // The planter's pouch refills; dame holds the gift.
        let knight_view = store.mine("knight", now).expect("mine");
        assert_eq!(knight_view.pouch, 3);
        assert_eq!(knight_view.planted.len(), 1);
        assert_eq!(knight_view.planted[0].opened_by.as_deref(), Some("dame"));
        let dame_view = store.mine("dame", now).expect("dame mine");
        assert_eq!(dame_view.received.len(), 1);
        assert_eq!(dame_view.received[0].planter, "knight");
    }

    #[test]
    fn near_hides_the_gift_and_the_giver() {
        let (_dir, store) = store();
        let now = 1_000_000;
        store
            .plant(
                "knight",
                "time",
                "secret words",
                fix(HOME.0, HOME.1, now),
                200,
                now,
            )
            .expect("plant");
        let near = store
            .near("dame", HOME.0, HOME.1, 500.0, now)
            .expect("near");
        assert_eq!(near.len(), 1);
        let text = serde_json::to_string(&near[0]).expect("json");
        assert!(
            !text.contains("secret words"),
            "the note never rides the map: {text}"
        );
        assert!(
            !text.contains("knight"),
            "the planter never rides the map: {text}"
        );
    }

    #[test]
    fn rendezvous_runs_its_window_and_wipes() {
        let (_dir, store) = store();
        let now = 1_000_000;
        // A second involvement is refused while one stands.
        store.rv_ask("knight", "dame", now).expect("ask");
        assert!(store.rv_ask("knight", "mabel", now).is_err());
        assert!(store.rv_ask("mabel", "dame", now).is_err());
        let view = store.rv_state("dame", now);
        assert_eq!(view.standing, "asked_in");
        // NO clears quietly.
        store.rv_answer("dame", false, now).expect("answer no");
        assert_eq!(store.rv_state("knight", now).standing, "none");
        // YES opens the window; fixes feed the compass.
        store.rv_ask("knight", "dame", now).expect("ask again");
        store.rv_answer("dame", true, now).expect("answer yes");
        store
            .rv_fix("knight", fix(HOME.0, HOME.1, now), now)
            .expect("knight fix");
        store
            .rv_fix("dame", fix(HOME.0 + 0.0045, HOME.1, now), now)
            .expect("dame fix");
        let view = store.rv_state("knight", now);
        assert_eq!(view.standing, "together");
        let compass = view.compass.expect("compass");
        // ~500 m north of knight: "a good walk", 500, bearing ~0.
        assert_eq!(compass.band, "a good walk");
        assert_eq!(compass.distance_m, Some(500));
        let bearing = compass.bearing_deg.expect("bearing");
        assert!(bearing < 1.0 || bearing > 359.0);
        // A stale partner step is spoken, not papered over.
        let stale = store.rv_state("knight", now + FIX_FRESH_SECONDS + 10);
        let compass = stale.compass.expect("stale compass");
        assert_eq!(compass.band, "waiting");
        assert!(!compass.partner_fresh);
        // Leave wipes: the leaver is clean; the partner learns
        // it exactly once.
        store
            .rv_fix("dame", fix(HOME.0 + 0.0045, HOME.1, now + 100), now + 100)
            .expect("dame fix 2");
        assert!(store.rv_leave("knight", now + 100));
        assert_eq!(store.rv_state("knight", now + 100).standing, "none");
        let partner_view = store.rv_state("dame", now + 100);
        assert_eq!(partner_view.standing, "none");
        assert_eq!(partner_view.ended.as_deref(), Some("left"));
        assert_eq!(store.rv_state("dame", now + 100).ended, None);
        // Nothing stands to fix into any more.
        assert!(
            store
                .rv_fix("dame", fix(HOME.0, HOME.1, now + 100), now + 100)
                .is_err()
        );
    }

    #[test]
    fn rendezvous_window_expiry_ends_both_sides() {
        let (_dir, store) = store();
        let now = 1_000_000;
        store.rv_ask("knight", "dame", now).expect("ask");
        store.rv_answer("dame", true, now).expect("yes");
        let later = now + RENDEZVOUS_SECONDS + 1;
        let view = store.rv_state("knight", later);
        assert_eq!(view.standing, "none");
        assert_eq!(view.ended.as_deref(), Some("window"));
        assert_eq!(
            store.rv_state("dame", later).ended.as_deref(),
            Some("window")
        );
    }

    fn token(seed: &str) -> String {
        // A 64-char lowercase hex stand-in (the phone's real
        // tokens are SHA-256 hex; the store only keeps shape).
        let mut out = String::new();
        let bytes = seed.as_bytes();
        while out.len() < 64 {
            for b in bytes {
                out.push_str(&format!("{b:02x}"));
            }
        }
        out.truncate(64);
        out
    }

    #[test]
    fn bloom_needs_three_distinct_tokens() {
        let (_dir, store) = store();
        let now = 86_400 * 100;
        let cell = (30_762, -86_571);
        store
            .bloom_contribute(cell, &token("aaaa"), now)
            .expect("one");
        store
            .bloom_contribute(cell, &token("bbbb"), now)
            .expect("two");
        // One token again is still one token.
        store
            .bloom_contribute(cell, &token("aaaa"), now)
            .expect("one again");
        let flowers = store
            .bloom_flowers(HOME.0, HOME.1, 1000.0, now)
            .expect("flowers");
        assert!(flowers.is_empty(), "two tokens must not bloom: {flowers:?}");
        store
            .bloom_contribute(cell, &token("cccc"), now)
            .expect("three");
        let flowers = store
            .bloom_flowers(HOME.0, HOME.1, 1000.0, now)
            .expect("flowers");
        assert_eq!(flowers.len(), 1);
        // The flower stands at the cell's centre.
        assert!((flowers[0].0 - 30.7625).abs() < 1e-9);
        assert!((flowers[0].1 - -86.5705).abs() < 1e-9);
    }

    #[test]
    fn bloom_window_closes_behind_old_tokens() {
        let (_dir, store) = store();
        let day0 = 86_400 * 100;
        let cell = (30_762, -86_571);
        for seed in ["aaaa", "bbbb", "cccc"] {
            store
                .bloom_contribute(cell, &token(seed), day0)
                .expect("plant");
        }
        let later = day0 + (BLOOM_WINDOW_DAYS + 1) * 86_400;
        let flowers = store
            .bloom_flowers(HOME.0, HOME.1, 1000.0, later)
            .expect("flowers");
        assert!(flowers.is_empty(), "a 33-day-old bloom has closed");
        // Malformed contributions are refused in words.
        assert!(store.bloom_contribute(cell, "not-a-token", day0).is_err());
        assert!(
            store
                .bloom_contribute((999_999, 0), &token("aaaa"), day0)
                .is_err()
        );
    }

    #[test]
    fn bloom_intake_is_rate_bounded() {
        let (_dir, store) = store();
        let now = 86_400 * 100;
        let cell = (30_762, -86_571);
        for i in 0..BLOOM_MAX_PER_MINUTE {
            store
                .bloom_contribute(cell, &token(&format!("t{i:04}")), now)
                .expect("within the bound");
        }
        assert!(matches!(
            store.bloom_contribute(cell, &token("over"), now),
            Err(GameError::RateLimited(_))
        ));
        // The next minute opens again.
        store
            .bloom_contribute(cell, &token("over"), now + 61)
            .expect("next minute");
    }
}
