//! Melee: netplay session announcements, match results, tournaments,
//! leaderboards, and replay management (public-facing name "Macksie
//! Arcade"). Core never hosts or relays netplay traffic itself, and
//! never touches ROMs — it only lets one of an identity's own trusted
//! devices announce sessions, report match results, and manage
//! tournaments so that identity's other devices and friends can find
//! and participate.
//!
//! Earlier vision notes described an "Arcade betting feature" and this
//! comment used to point at it. **That direction is withdrawn** — see
//! `docs/ARCADE_V1.md`. Real-money wagering is not being built: no wager
//! escrow, no automated settlement, no payouts derived from match results.
//! Bitcoin's place in Arcade is voluntary tips and server funding, kept
//! structurally separate from outcomes.
//!
//! This module is session discovery, match result signing, tournament
//! management, and leaderboard aggregation.

use crate::error::AppResult;
use crate::paths::state_dir;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

/// An unrefreshed session is treated as abandoned and stops being listed
/// after this long — announcing again (e.g. the client re-announces every
/// few minutes while hosting) keeps it alive.
const SESSION_TTL_SECONDS: u64 = 60 * 60;
const REQUEST_FRESHNESS_SECONDS: u64 = 5 * 60;
const MAX_GAME_TITLE_LEN: usize = 120;
const MAX_ADDRESS_LEN: usize = 256;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MeleeSession {
    pub session_id: String,
    pub host_device_id: String,
    pub game_title: String,
    pub netplay_address: String,
    pub announced_at_unix: u64,
}

/// A signed request from one of this identity's own trusted devices,
/// announcing (or refreshing) the netplay session it's hosting — same
/// signed-LAN-request shape as Vault's `FileListRequest`/`FileUploadRequest`
/// in `files.rs`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AnnounceSessionRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub game_title: String,
    pub netplay_address: String,
    pub announced_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct AnnounceSessionProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    game_title: &'a str,
    netplay_address: &'a str,
    announced_at_unix: u64,
}

impl AnnounceSessionRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported melee protocol version".to_string());
        }

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            game_title: &self.game_title,
            netplay_address: &self.netplay_address,
            announced_at_unix: self.announced_at_unix,
        })
        .map_err(|error| format!("Could not serialize melee session proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

/// A signed request from one of this identity's own trusted devices, asking
/// for the currently active netplay sessions — same shape as
/// `AnnounceSessionRequest` but with no session fields to sign over.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ListSessionsRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct ListSessionsProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    requested_at_unix: u64,
}

impl ListSessionsRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported melee protocol version".to_string());
        }

        let proof = serde_json::to_vec(&ListSessionsProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize melee list proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

pub fn verify_signature_from_route(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
) -> AppResult<()> {
    verify_signature(proof, signature_base64, public_key_base64)
}

fn verify_signature(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid device public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Device public key must contain 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid device Ed25519 key: {error}"))?;

    let signature_data = STANDARD
        .decode(signature_base64)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| "Melee request signature verification failed".to_string())
}

#[derive(Default, Deserialize, Serialize)]
struct MeleeSessionFile {
    sessions: Vec<MeleeSession>,
}

// ---------------------------------------------------------------------------
// Match results
// ---------------------------------------------------------------------------

/// The outcome for one player in a match.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct PlayerResult {
    pub identity: String,
    pub score: u64,
    pub outcome: MatchOutcome,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum MatchOutcome {
    Win,
    Loss,
    Draw,
}

/// A signed match result — reported by the game mod after a match ends.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MeleeMatchResult {
    pub result_id: String,
    pub session_id: String,
    pub game: String,
    pub players: Vec<PlayerResult>,
    pub replay_hash: Option<String>,
    pub signed_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct MatchResultProof<'a> {
    protocol_version: u8,
    result_id: &'a str,
    session_id: &'a str,
    game: &'a str,
    players: &'a [PlayerResult],
    replay_hash: &'a Option<String>,
    signed_at_unix: u64,
}

impl MeleeMatchResult {
    pub fn verify(&self, public_key_base64: &str) -> AppResult<()> {
        let proof = serde_json::to_vec(&MatchResultProof {
            protocol_version: 1,
            result_id: &self.result_id,
            session_id: &self.session_id,
            game: &self.game,
            players: &self.players,
            replay_hash: &self.replay_hash,
            signed_at_unix: self.signed_at_unix,
        })
        .map_err(|error| format!("Could not serialize match result proof: {error}"))?;

        verify_signature(&proof, &self.signature, public_key_base64)
    }
}

// ---------------------------------------------------------------------------
// Tournaments
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum TournamentState {
    Open,
    InProgress,
    Completed,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Tournament {
    pub tournament_id: String,
    pub game: String,
    pub creator_identity: String,
    pub max_players: u32,
    pub entry_fee_sats: Option<u64>,
    pub state: TournamentState,
    pub created_at_unix: u64,
    pub players: Vec<String>,
    pub results: Option<Vec<PlayerResult>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct TournamentAnnouncement {
    pub tournament_id: String,
    pub game: String,
    pub creator_identity: String,
    pub max_players: u32,
    pub entry_fee_sats: Option<u64>,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct TournamentProof<'a> {
    protocol_version: u8,
    tournament_id: &'a str,
    game: &'a str,
    creator_identity: &'a str,
    max_players: u32,
    entry_fee_sats: &'a Option<u64>,
    created_at_unix: u64,
}

impl TournamentAnnouncement {
    pub fn verify(&self, public_key_base64: &str) -> AppResult<()> {
        let proof = serde_json::to_vec(&TournamentProof {
            protocol_version: 1,
            tournament_id: &self.tournament_id,
            game: &self.game,
            creator_identity: &self.creator_identity,
            max_players: self.max_players,
            entry_fee_sats: &self.entry_fee_sats,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize tournament proof: {error}"))?;

        verify_signature(&proof, &self.signature, public_key_base64)
    }
}

// ---------------------------------------------------------------------------
// Leaderboard
// ---------------------------------------------------------------------------

/// An aggregated leaderboard entry — one row per identity per game.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct LeaderboardEntry {
    pub identity: String,
    pub game: String,
    pub total_score: u64,
    pub matches_played: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

// ---------------------------------------------------------------------------
// Replay metadata (bytes live in Vault; this is the index entry)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ReplayEntry {
    pub replay_id: String,
    pub session_id: String,
    pub game: String,
    pub blake3_hash: String,
    pub size_bytes: u64,
    pub stored_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct MeleeEventFile {
    sessions: Vec<MeleeSession>,
    results: Vec<MeleeMatchResult>,
    tournaments: Vec<Tournament>,
    replays: Vec<ReplayEntry>,
}

pub struct MeleeStore {
    path: PathBuf,
    /// One active session per host device — a device announcing again just
    /// replaces its own previous session, which is also how a device stops
    /// hosting one game and starts hosting another.
    sessions: Mutex<HashMap<String, MeleeSession>>,
    results: Mutex<Vec<MeleeMatchResult>>,
    tournaments: Mutex<HashMap<String, Tournament>>,
    replays: Mutex<Vec<ReplayEntry>>,
    seen_requests: Mutex<HashMap<String, u64>>,
}

pub fn load_melee_store(base_dir: Option<&Path>) -> AppResult<MeleeStore> {
    let dir = state_dir(base_dir)?;

    MeleeStore::load_from_path(dir.join("melee.json"))
}

impl MeleeStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let event_file = load_event_file(&path)?;

        Ok(Self {
            path,
            sessions: Mutex::new(
                event_file
                    .sessions
                    .into_iter()
                    .map(|session| (session.host_device_id.clone(), session))
                    .collect(),
            ),
            results: Mutex::new(event_file.results),
            tournaments: Mutex::new(
                event_file
                    .tournaments
                    .into_iter()
                    .map(|t| (t.tournament_id.clone(), t))
                    .collect(),
            ),
            replays: Mutex::new(event_file.replays),
            seen_requests: Mutex::new(HashMap::new()),
        })
    }

    fn save_event_file(&self) -> AppResult<()> {
        let sessions: Vec<MeleeSession> = self
            .sessions
            .lock()
            .map_err(|_| "Melee session lock failed".to_string())?
            .values()
            .cloned()
            .collect();
        let results = self
            .results
            .lock()
            .map_err(|_| "Melee results lock failed".to_string())?
            .clone();
        let tournaments: Vec<Tournament> = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?
            .values()
            .cloned()
            .collect();
        let replays = self
            .replays
            .lock()
            .map_err(|_| "Melee replay lock failed".to_string())?
            .clone();

        let file = MeleeEventFile {
            sessions,
            results,
            tournaments,
            replays,
        };

        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid melee path: {}", self.path.display()))?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

        let text = serde_json::to_string_pretty(&file)
            .map_err(|error| format!("Could not serialize melee events: {error}"))?;

        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|error| format!("Could not open {}: {error}", self.path.display()))?;

        f.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", self.path.display()))?;

        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", self.path.display()))
    }

    /// Accept a signed LAN request exactly once and only near its signed
    /// time — same replay-protection shape as Vault's
    /// `FileStore::accept_signed_request`.
    pub fn accept_signed_request(&self, signature: &str, signed_at_unix: u64) -> AppResult<()> {
        let now = now_unix()?;
        if now.abs_diff(signed_at_unix) > REQUEST_FRESHNESS_SECONDS {
            return Err("Melee request timestamp is outside the allowed window".to_string());
        }

        let mut seen = self
            .seen_requests
            .lock()
            .map_err(|_| "Melee replay cache lock failed".to_string())?;
        seen.retain(|_, timestamp| now.abs_diff(*timestamp) <= REQUEST_FRESHNESS_SECONDS);

        if seen.contains_key(signature) {
            return Err("Melee request has already been used".to_string());
        }
        seen.insert(signature.to_string(), signed_at_unix);
        Ok(())
    }

    pub fn announce(
        &self,
        host_device_id: String,
        game_title: String,
        netplay_address: String,
        announced_at_unix: u64,
    ) -> AppResult<MeleeSession> {
        let game_title = game_title.trim().to_string();
        let netplay_address = netplay_address.trim().to_string();

        if game_title.is_empty() || game_title.chars().count() > MAX_GAME_TITLE_LEN {
            return Err(format!(
                "game_title must be 1-{MAX_GAME_TITLE_LEN} characters"
            ));
        }
        if netplay_address.is_empty() || netplay_address.chars().count() > MAX_ADDRESS_LEN {
            return Err(format!(
                "netplay_address must be 1-{MAX_ADDRESS_LEN} characters"
            ));
        }

        let session = MeleeSession {
            session_id: Uuid::new_v4().to_string(),
            host_device_id,
            game_title,
            netplay_address,
            announced_at_unix,
        };

        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Melee session lock failed".to_string())?;
        sessions.insert(session.host_device_id.clone(), session.clone());

        drop(sessions);
        self.save_event_file()?;

        Ok(session)
    }

    /// Every session announced within the last hour — an older one is
    /// treated as abandoned (its host stopped re-announcing) and filtered
    /// out of the list, though it isn't deleted from disk until the next
    /// successful `announce` call rewrites the file.
    pub fn list_active(&self) -> AppResult<Vec<MeleeSession>> {
        let now = now_unix()?;
        let sessions = self
            .sessions
            .lock()
            .map_err(|_| "Melee session lock failed".to_string())?;

        Ok(sessions
            .values()
            .filter(|session| now.saturating_sub(session.announced_at_unix) <= SESSION_TTL_SECONDS)
            .cloned()
            .collect())
    }

    // -- Match results -------------------------------------------------------

    pub fn record_match_result(
        &self,
        session_id: String,
        game: String,
        players: Vec<PlayerResult>,
        replay_hash: Option<String>,
        signed_at_unix: u64,
        signature: String,
    ) -> AppResult<MeleeMatchResult> {
        if players.is_empty() {
            return Err("Match result must have at least one player".to_string());
        }

        let result = MeleeMatchResult {
            result_id: Uuid::new_v4().to_string(),
            session_id,
            game,
            players,
            replay_hash,
            signed_at_unix,
            signature,
        };

        let mut results = self
            .results
            .lock()
            .map_err(|_| "Melee results lock failed".to_string())?;
        results.push(result.clone());

        drop(results);
        self.save_event_file()?;

        Ok(result)
    }

    pub fn list_match_results(&self, game: Option<&str>) -> AppResult<Vec<MeleeMatchResult>> {
        let results = self
            .results
            .lock()
            .map_err(|_| "Melee results lock failed".to_string())?;

        Ok(results
            .iter()
            .filter(|r| game.is_none_or(|g| r.game == g))
            .cloned()
            .collect())
    }

    // -- Tournaments ---------------------------------------------------------

    pub fn create_tournament(
        &self,
        game: String,
        creator_identity: String,
        max_players: u32,
        entry_fee_sats: Option<u64>,
        created_at_unix: u64,
        _signature: String,
    ) -> AppResult<Tournament> {
        let tournament = Tournament {
            tournament_id: Uuid::new_v4().to_string(),
            game,
            creator_identity,
            max_players,
            entry_fee_sats,
            state: TournamentState::Open,
            created_at_unix,
            players: Vec::new(),
            results: None,
        };

        let mut tournaments = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?;
        tournaments.insert(tournament.tournament_id.clone(), tournament.clone());

        drop(tournaments);
        self.save_event_file()?;

        Ok(tournament)
    }

    pub fn join_tournament(
        &self,
        tournament_id: &str,
        player_identity: String,
    ) -> AppResult<Tournament> {
        let mut tournaments = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?;

        let tournament = tournaments
            .get_mut(tournament_id)
            .ok_or_else(|| "Unknown tournament".to_string())?;

        if tournament.state != TournamentState::Open {
            return Err("Tournament is not open for joining".to_string());
        }
        if tournament.players.len() >= tournament.max_players as usize {
            return Err("Tournament is full".to_string());
        }
        if tournament.players.contains(&player_identity) {
            return Err("Player already in tournament".to_string());
        }

        tournament.players.push(player_identity);

        let result = tournament.clone();
        drop(tournaments);
        self.save_event_file()?;

        Ok(result)
    }

    pub fn complete_tournament(
        &self,
        tournament_id: &str,
        results: Vec<PlayerResult>,
    ) -> AppResult<Tournament> {
        let mut tournaments = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?;

        let tournament = tournaments
            .get_mut(tournament_id)
            .ok_or_else(|| "Unknown tournament".to_string())?;

        tournament.state = TournamentState::Completed;
        tournament.results = Some(results);

        let result = tournament.clone();
        drop(tournaments);
        self.save_event_file()?;

        Ok(result)
    }

    pub fn get_tournament(&self, tournament_id: &str) -> AppResult<Tournament> {
        let tournaments = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?;

        tournaments
            .get(tournament_id)
            .cloned()
            .ok_or_else(|| "Unknown tournament".to_string())
    }

    pub fn list_tournaments(&self, game: Option<&str>) -> AppResult<Vec<Tournament>> {
        let tournaments = self
            .tournaments
            .lock()
            .map_err(|_| "Melee tournament lock failed".to_string())?;

        Ok(tournaments
            .values()
            .filter(|t| game.is_none_or(|g| t.game == g))
            .cloned()
            .collect())
    }

    // -- Replays -------------------------------------------------------------

    pub fn store_replay(
        &self,
        session_id: String,
        game: String,
        blake3_hash: String,
        size_bytes: u64,
    ) -> AppResult<ReplayEntry> {
        let entry = ReplayEntry {
            replay_id: Uuid::new_v4().to_string(),
            session_id,
            game,
            blake3_hash,
            size_bytes,
            stored_at_unix: now_unix()?,
        };

        let mut replays = self
            .replays
            .lock()
            .map_err(|_| "Melee replay lock failed".to_string())?;
        replays.push(entry.clone());

        drop(replays);
        self.save_event_file()?;

        Ok(entry)
    }

    pub fn list_replays(&self, game: Option<&str>) -> AppResult<Vec<ReplayEntry>> {
        let replays = self
            .replays
            .lock()
            .map_err(|_| "Melee replay lock failed".to_string())?;

        Ok(replays
            .iter()
            .filter(|r| game.is_none_or(|g| r.game == g))
            .cloned()
            .collect())
    }

    // -- Leaderboard ---------------------------------------------------------

    pub fn leaderboard(&self, game: &str) -> AppResult<Vec<LeaderboardEntry>> {
        let results = self
            .results
            .lock()
            .map_err(|_| "Melee results lock failed".to_string())?;

        let mut map: HashMap<String, LeaderboardEntry> = HashMap::new();

        for result in results.iter().filter(|r| r.game == game) {
            for player in &result.players {
                let entry =
                    map.entry(player.identity.clone())
                        .or_insert_with(|| LeaderboardEntry {
                            identity: player.identity.clone(),
                            game: game.to_string(),
                            total_score: 0,
                            matches_played: 0,
                            wins: 0,
                            losses: 0,
                            draws: 0,
                        });

                entry.total_score += player.score;
                entry.matches_played += 1;
                match player.outcome {
                    MatchOutcome::Win => entry.wins += 1,
                    MatchOutcome::Loss => entry.losses += 1,
                    MatchOutcome::Draw => entry.draws += 1,
                }
            }
        }

        let mut entries: Vec<LeaderboardEntry> = map.into_values().collect();
        entries.sort_by_key(|b| std::cmp::Reverse(b.total_score));
        Ok(entries)
    }
}

fn load_event_file(path: &Path) -> AppResult<MeleeEventFile> {
    if !path.exists() {
        return Ok(MeleeEventFile::default());
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    // Support both old (MeleeSessionFile) and new (MeleeEventFile) formats.
    if let Ok(file) = serde_json::from_str::<MeleeEventFile>(&text) {
        return Ok(file);
    }

    // Legacy format: sessions-only file.
    let old: MeleeSessionFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid melee file {}: {error}", path.display()))?;

    Ok(MeleeEventFile {
        sessions: old.sessions,
        ..MeleeEventFile::default()
    })
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use tempfile::tempdir;

    fn generate_key() -> SigningKey {
        use getrandom::{SysRng, rand_core::UnwrapErr};
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    #[test]
    fn announce_then_list_returns_the_session() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");
        let now = now_unix().expect("now");

        let session = store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:55435".to_string(),
                now,
            )
            .expect("announce session");

        let active = store.list_active().expect("list active");
        assert_eq!(active, vec![session]);
    }

    #[test]
    fn re_announcing_the_same_device_replaces_its_session() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");
        let now = now_unix().expect("now");

        store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:1".to_string(),
                now,
            )
            .expect("first announce");
        store
            .announce(
                "host-1".to_string(),
                "F-Zero".to_string(),
                "100.64.0.1:2".to_string(),
                now,
            )
            .expect("second announce");

        let active = store.list_active().expect("list active");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].game_title, "F-Zero");
    }

    #[test]
    fn expired_sessions_are_not_listed() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:1".to_string(),
                0,
            )
            .expect("announce session");

        let active = store.list_active().expect("list active");
        assert!(active.is_empty());
    }

    #[test]
    fn rejects_blank_or_oversized_fields() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        assert!(
            store
                .announce(
                    "host-1".to_string(),
                    "  ".to_string(),
                    "addr".to_string(),
                    1
                )
                .is_err()
        );
        assert!(
            store
                .announce(
                    "host-1".to_string(),
                    "Mario Kart".to_string(),
                    "x".repeat(MAX_ADDRESS_LEN + 1),
                    1,
                )
                .is_err()
        );
    }

    #[test]
    fn signed_announce_request_round_trips() {
        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = AnnounceSessionRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            game_title: "Mario Kart".to_string(),
            netplay_address: "100.64.0.1:55435".to_string(),
            announced_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            game_title: &request.game_title,
            netplay_address: &request.netplay_address,
            announced_at_unix: request.announced_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        request
            .verify(&public_key)
            .expect("valid signature must verify");
    }

    #[test]
    fn signed_announce_request_rejects_tampering() {
        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = AnnounceSessionRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            game_title: "Mario Kart".to_string(),
            netplay_address: "100.64.0.1:55435".to_string(),
            announced_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            game_title: &request.game_title,
            netplay_address: &request.netplay_address,
            announced_at_unix: request.announced_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());
        request.netplay_address = "attacker-controlled:1".to_string();

        let error = request
            .verify(&public_key)
            .expect_err("tampered request must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn replayed_signature_is_rejected() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        let now = now_unix().expect("now");
        store
            .accept_signed_request("sig-1", now)
            .expect("first use accepted");

        let error = store
            .accept_signed_request("sig-1", now)
            .expect_err("replay must be rejected");
        assert!(error.contains("already been used"));
    }
}
