//! Calls — voice and video between the world's two members
//! (RESEARCH-REFRESH-2026-11-27 §1.3).
//!
//! The Core is a dumb relay for calls, exactly as the research
//! specifies: it holds the *invitation* as a durable object (so a
//! call can ring a phone whose app is not currently looking), it
//! passes signaling envelopes (SDP offer/answer, ICE candidates)
//! between the two authenticated members, and it issues the
//! short-lived TURN credentials each side presents to the house
//! relay. Media never touches the Core: audio and video flow
//! peer-to-peer, DTLS-SRTP encrypted by construction, relayed by
//! coturn only when a direct path cannot be found — and a TURN
//! relay sees ciphertext only.
//!
//! Call state is deliberately minimal and honest: a call is
//! ringing, active, declined, ended, or missed. Ringing lasts
//! [`RING_TTL_SECS`]; past that the call reads as missed, which is
//! the truth — nobody answered. There is no "delivered" or "seen"
//! fiction anywhere in this file.
//!
//! The stores ride the same rails as Talk (`crate::messages`):
//! JSON snapshots in the state directory, mode 0600, written on
//! every change. At two members the whole call history is a
//! pocketful of records; the stores keep only the newest
//! [`MAX_CALLS_KEPT`] calls and [`MAX_SIGNAL_EVENTS_KEPT`] signal
//! envelopes so the files cannot grow without bound.

use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type HmacSha1 = Hmac<Sha1>;

/// How long an invitation rings before it becomes a missed call.
/// The research's number (§1.3): long enough for a wake to land
/// and a person to reach their phone, short enough that a caller
/// is not left hanging in silence.
pub const RING_TTL_SECS: u64 = 60;

/// The largest single signaling envelope, in bytes. An SDP offer
/// with a full ICE candidate set is a few KiB; 64 KiB is generous
/// headroom, and anything larger is not signaling.
pub const MAX_SIGNAL_PAYLOAD_BYTES: usize = 64 * 1024;

/// How long an issued TURN credential stays valid. coturn's
/// REST-style usernames carry their own expiry (`<expiry>:<name>`);
/// an hour covers any call this house will hold, and a fresh pair
/// is one request away (ICE restart asks for new ones).
pub const TURN_CREDENTIAL_TTL_SECS: u64 = 3600;

const MAX_CALLS_KEPT: usize = 64;
const MAX_SIGNAL_EVENTS_KEPT: usize = 512;
const MAX_NAME_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallKind {
    Voice,
    Video,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallState {
    Ringing,
    Active,
    Declined,
    Ended,
    Missed,
}

impl CallState {
    /// A finished call takes no more signaling and no transitions.
    pub fn is_finished(self) -> bool {
        matches!(
            self,
            CallState::Declined | CallState::Ended | CallState::Missed
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CallRecord {
    /// Sequence id, from 1 — also the poll cursor for listings.
    pub id: u64,
    pub from: String,
    pub to: String,
    pub kind: CallKind,
    pub state: CallState,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
}

/// One signaling envelope: an SDP offer or answer, or a single
/// trickled ICE candidate, as an opaque string the Core never
/// reads. `kind` is one of `offer`, `answer`, `ice` — the only
/// three things two WebRTC peers ever need to say through a
/// relay before they can talk directly.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalEvent {
    /// Sequence id, from 1 — the poll cursor for signal listings.
    pub id: u64,
    pub call_id: u64,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub payload: String,
    pub at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct CallsFile {
    next_id: u64,
    #[serde(default)]
    calls: Vec<CallRecord>,
}

#[derive(Default, Serialize, Deserialize)]
struct SignalFile {
    next_id: u64,
    #[serde(default)]
    events: Vec<SignalEvent>,
}

/// The call + signal stores, side by side in one struct because
/// they share a lifecycle: a signal envelope means nothing without
/// the call it belongs to, and pruning follows the call's state.
pub struct CallStore {
    calls_path: PathBuf,
    signal_path: PathBuf,
    calls: Mutex<CallsFile>,
    signal: Mutex<SignalFile>,
}

pub fn load_call_store(base_dir: Option<&Path>) -> AppResult<CallStore> {
    let dir = crate::paths::state_dir(base_dir)?;
    CallStore::load_from_paths(dir.join("talk-calls.json"), dir.join("talk-signal.json"))
}

impl CallStore {
    pub fn load_from_paths(calls_path: PathBuf, signal_path: PathBuf) -> AppResult<Self> {
        let calls: CallsFile = load_json(&calls_path)?;
        let signal: SignalFile = load_json(&signal_path)?;
        Ok(Self {
            calls_path,
            signal_path,
            calls: Mutex::new(calls),
            signal: Mutex::new(signal),
        })
    }

    fn save_calls(&self, file: &CallsFile) -> AppResult<()> {
        save_json(&self.calls_path, file)
    }

    fn save_signal(&self, file: &SignalFile) -> AppResult<()> {
        save_json(&self.signal_path, file)
    }

    /// The state a call is in *now*: a ringing call past its
    /// ring window is a missed call, whatever the file says. The
    /// transition is persisted by the next write; reads compute
    /// it on the fly so no timer has to run for the truth to be
    /// true.
    fn effective(call: &CallRecord, now: u64) -> CallState {
        if call.state == CallState::Ringing && now > call.created_at.saturating_add(RING_TTL_SECS) {
            CallState::Missed
        } else {
            call.state
        }
    }

    fn present(call: &CallRecord, now: u64) -> CallRecord {
        let mut shown = call.clone();
        shown.state = Self::effective(call, now);
        shown
    }

    /// Open a call. One open call at a time between the pair —
    /// a second invitation while one is ringing or active is
    /// refused, because there is nobody else it could be for.
    pub fn invite(&self, from: &str, to: &str, kind: CallKind, now: u64) -> AppResult<CallRecord> {
        require_name(from, "Caller")?;
        require_name(to, "Recipient")?;
        if from == to {
            return Err("A member cannot call themselves".to_string());
        }
        let mut file = self.calls.lock().expect("calls lock");
        for call in &file.calls {
            let state = Self::effective(call, now);
            if !state.is_finished()
                && ((call.from == from && call.to == to) || (call.from == to && call.to == from))
            {
                return Err("A call is already open".to_string());
            }
        }
        file.next_id += 1;
        let record = CallRecord {
            id: file.next_id,
            from: from.to_string(),
            to: to.to_string(),
            kind,
            state: CallState::Ringing,
            created_at: now,
            answered_at: None,
            ended_at: None,
        };
        file.calls.push(record.clone());
        if file.calls.len() > MAX_CALLS_KEPT {
            let excess = file.calls.len() - MAX_CALLS_KEPT;
            file.calls.drain(..excess);
        }
        self.save_calls(&file)?;
        Ok(record)
    }

    pub fn call_by_id(&self, id: u64, now: u64) -> AppResult<Option<CallRecord>> {
        let file = self.calls.lock().expect("calls lock");
        Ok(file
            .calls
            .iter()
            .find(|call| call.id == id)
            .map(|call| Self::present(call, now)))
    }

    /// One transition, with the rules enforced here so no route
    /// can improvise them:
    /// - `accept`: the callee only, while ringing → active.
    /// - `decline`: the callee only, while ringing → declined.
    /// - `hangup`: either party, while ringing or active →
    ///   ended. (A caller hanging up a ringing call *ends* it;
    ///   missed is reserved for a ring nobody answered.)
    pub fn transition(
        &self,
        member: &str,
        call_id: u64,
        action: &str,
        now: u64,
    ) -> AppResult<CallRecord> {
        let mut file = self.calls.lock().expect("calls lock");
        let Some(call) = file.calls.iter_mut().find(|call| call.id == call_id) else {
            return Err("That call does not stand".to_string());
        };
        // Persist the lazy truth first: an expired ring is missed
        // before any transition is judged against it.
        let state = Self::effective(call, now);
        call.state = state;
        match action {
            "accept" => {
                if member != call.to {
                    return Err("Only the called member can answer".to_string());
                }
                if call.state != CallState::Ringing {
                    return Err("That call is no longer ringing".to_string());
                }
                call.state = CallState::Active;
                call.answered_at = Some(now);
            }
            "decline" => {
                if member != call.to {
                    return Err("Only the called member can decline".to_string());
                }
                if call.state != CallState::Ringing {
                    return Err("That call is no longer ringing".to_string());
                }
                call.state = CallState::Declined;
                call.ended_at = Some(now);
            }
            "hangup" => {
                if member != call.from && member != call.to {
                    return Err("That call is not yours to end".to_string());
                }
                if call.state.is_finished() {
                    return Err("That call has already ended".to_string());
                }
                call.state = CallState::Ended;
                call.ended_at = Some(now);
            }
            _ => return Err("That is not a call action".to_string()),
        }
        let record = call.clone();
        self.save_calls(&file)?;
        Ok(record)
    }

    /// The member's calls, newest last: everything newer than
    /// `since`, plus — whatever the cursor says — any call
    /// currently ringing *for* the member, so a phone that opens
    /// Talk late still sees the invitation standing there.
    pub fn list_for(&self, member: &str, since: u64, now: u64) -> AppResult<Vec<CallRecord>> {
        let file = self.calls.lock().expect("calls lock");
        Ok(file
            .calls
            .iter()
            .filter(|call| call.from == member || call.to == member)
            .filter(|call| {
                call.id > since
                    || (call.to == member && Self::effective(call, now) == CallState::Ringing)
            })
            .map(|call| Self::present(call, now))
            .collect())
    }

    pub fn latest_call_id(&self) -> AppResult<u64> {
        let file = self.calls.lock().expect("calls lock");
        Ok(file.next_id)
    }

    /// Pass one signaling envelope to the other party of a call.
    /// The call must exist, the sender must be one of its two
    /// parties, and it must not be finished — envelopes for a
    /// dead call are refused, not filed.
    pub fn signal(
        &self,
        from: &str,
        call_id: u64,
        kind: &str,
        payload: &str,
        now: u64,
    ) -> AppResult<SignalEvent> {
        if !matches!(kind, "offer" | "answer" | "ice") {
            return Err("That is not a signaling envelope".to_string());
        }
        if payload.len() > MAX_SIGNAL_PAYLOAD_BYTES {
            return Err(format!(
                "Signaling envelope exceeds {MAX_SIGNAL_PAYLOAD_BYTES} bytes"
            ));
        }
        let call = self
            .call_by_id(call_id, now)?
            .ok_or_else(|| "That call does not stand".to_string())?;
        if call.state.is_finished() {
            return Err("That call has already ended".to_string());
        }
        let to = if from == call.from {
            call.to.clone()
        } else if from == call.to {
            call.from.clone()
        } else {
            return Err("That call is not yours".to_string());
        };
        let mut file = self.signal.lock().expect("signal lock");
        file.next_id += 1;
        let event = SignalEvent {
            id: file.next_id,
            call_id,
            from: from.to_string(),
            to,
            kind: kind.to_string(),
            payload: payload.to_string(),
            at: now,
        };
        file.events.push(event.clone());
        if file.events.len() > MAX_SIGNAL_EVENTS_KEPT {
            let excess = file.events.len() - MAX_SIGNAL_EVENTS_KEPT;
            file.events.drain(..excess);
        }
        self.save_signal(&file)?;
        Ok(event)
    }

    /// The envelopes addressed to a member, newer than `since`.
    pub fn signal_for(&self, member: &str, since: u64) -> AppResult<Vec<SignalEvent>> {
        let file = self.signal.lock().expect("signal lock");
        Ok(file
            .events
            .iter()
            .filter(|event| event.to == member && event.id > since)
            .cloned()
            .collect())
    }
}

/// The house relay's coordinates + shared secret, as the Core
/// holds them. Built once at bind from `CoreConfig` (see
/// `server.rs`); `None` there means the house has no relay and
/// calls travel on direct candidates only — which on one LAN is
/// the whole story anyway.
#[derive(Clone, Debug)]
pub struct TurnServer {
    pub host: String,
    pub port: u16,
    pub tls_port: u16,
    secret: String,
}

/// One ICE server entry, as WebRTC wants it: the URLs to try and
/// the short-lived credential pair for the relay among them.
#[derive(Clone, Debug, Serialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
    /// Unix time at which the credential stops working at the
    /// relay — the phone asks for a fresh pair before then if a
    /// call is still standing.
    pub expires_at: u64,
}

impl TurnServer {
    pub fn new(host: String, port: u16, tls_port: u16, secret: String) -> Self {
        Self {
            host,
            port,
            tls_port,
            secret,
        }
    }

    /// Issue a fresh credential pair for one member, in coturn's
    /// REST shape: the username is `<expiry>:<member>` and the
    /// password is the base64 HMAC-SHA1 of the username under
    /// the shared secret. The secret itself never leaves the
    /// Core; what travels is good for an hour and one member.
    pub fn issue(&self, member: &str, now: u64) -> IceServer {
        let expires_at = now.saturating_add(TURN_CREDENTIAL_TTL_SECS);
        let username = format!("{expires_at}:{member}");
        let mut mac =
            HmacSha1::new_from_slice(self.secret.as_bytes()).expect("HMAC takes any key length");
        mac.update(username.as_bytes());
        let credential = BASE64.encode(mac.finalize().into_bytes());
        IceServer {
            urls: vec![
                format!("stun:{}:{}", self.host, self.port),
                format!("turn:{}:{}?transport=udp", self.host, self.port),
                format!("turn:{}:{}?transport=tcp", self.host, self.port),
                format!("turns:{}:{}?transport=tcp", self.host, self.tls_port),
            ],
            username,
            credential,
            expires_at,
        }
    }
}

fn require_name(value: &str, label: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} name is empty"));
    }
    if value.len() > MAX_NAME_BYTES {
        return Err(format!("{label} name exceeds {MAX_NAME_BYTES} bytes"));
    }
    Ok(())
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, CallStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = CallStore::load_from_paths(
            dir.path().join("talk-calls.json"),
            dir.path().join("talk-signal.json"),
        )
        .expect("call store");
        (dir, store)
    }

    #[test]
    fn invite_rings_and_only_the_callee_can_answer() {
        let (_dir, store) = store();
        let call = store
            .invite("knight", "dame", CallKind::Video, 1_000)
            .expect("invite");
        assert_eq!(call.state, CallState::Ringing);
        // The caller cannot answer his own call.
        assert!(
            store
                .transition("knight", call.id, "accept", 1_001)
                .is_err()
        );
        // A stranger cannot decline it.
        assert!(
            store
                .transition("mallory", call.id, "decline", 1_001)
                .is_err()
        );
        let answered = store
            .transition("dame", call.id, "accept", 1_002)
            .expect("accept");
        assert_eq!(answered.state, CallState::Active);
        assert_eq!(answered.answered_at, Some(1_002));
        // And either side can hang it up.
        let ended = store
            .transition("knight", call.id, "hangup", 1_030)
            .expect("hangup");
        assert_eq!(ended.state, CallState::Ended);
        assert_eq!(ended.ended_at, Some(1_030));
    }

    #[test]
    fn one_open_call_at_a_time_and_decline_frees_the_pair() {
        let (_dir, store) = store();
        let call = store
            .invite("knight", "dame", CallKind::Voice, 1_000)
            .expect("invite");
        assert!(
            store
                .invite("dame", "knight", CallKind::Voice, 1_001)
                .is_err()
        );
        store
            .transition("dame", call.id, "decline", 1_002)
            .expect("decline");
        let second = store
            .invite("dame", "knight", CallKind::Voice, 1_003)
            .expect("second invite");
        assert_eq!(second.state, CallState::Ringing);
    }

    #[test]
    fn an_unanswered_ring_becomes_missed() {
        let (_dir, store) = store();
        let call = store
            .invite("knight", "dame", CallKind::Voice, 1_000)
            .expect("invite");
        let later = store
            .call_by_id(call.id, 1_000 + RING_TTL_SECS + 1)
            .expect("read")
            .expect("call");
        assert_eq!(later.state, CallState::Missed);
        // And a missed call can no longer be answered.
        assert!(
            store
                .transition("dame", call.id, "accept", 1_000 + RING_TTL_SECS + 2)
                .is_err()
        );
    }

    #[test]
    fn signaling_reaches_only_the_other_party_and_dies_with_the_call() {
        let (_dir, store) = store();
        let call = store
            .invite("knight", "dame", CallKind::Voice, 1_000)
            .expect("invite");
        let offer = store
            .signal("knight", call.id, "offer", "v=0...", 1_001)
            .expect("offer");
        assert_eq!(offer.to, "dame");
        assert_eq!(store.signal_for("dame", 0).expect("list").len(), 1);
        assert!(store.signal_for("knight", 0).expect("list").is_empty());
        assert!(
            store
                .signal("mallory", call.id, "ice", "candidate:...", 1_002)
                .is_err()
        );
        assert!(store.signal("dame", call.id, "bogus", "x", 1_002).is_err());
        store
            .transition("dame", call.id, "decline", 1_003)
            .expect("decline");
        assert!(
            store
                .signal("knight", call.id, "ice", "candidate:...", 1_004)
                .is_err()
        );
    }

    #[test]
    fn turn_credentials_carry_the_expiry_and_the_members_name() {
        let turn = TurnServer::new(
            "turn.example".to_string(),
            3478,
            5349,
            "test-secret".to_string(),
        );
        let ice = turn.issue("dame", 1_700_000_000);
        assert_eq!(
            ice.username,
            format!("{}:dame", 1_700_000_000 + TURN_CREDENTIAL_TTL_SECS)
        );
        assert_eq!(ice.expires_at, 1_700_000_000 + TURN_CREDENTIAL_TTL_SECS);
        assert!(ice.urls.iter().any(|url| url.starts_with("turns:")));
        // The credential is the base64 HMAC-SHA1 of the username
        // under the secret — coturn's REST shape, verifiable here
        // byte for byte.
        let mut mac = HmacSha1::new_from_slice(b"test-secret").expect("hmac");
        mac.update(ice.username.as_bytes());
        assert_eq!(ice.credential, BASE64.encode(mac.finalize().into_bytes()));
        assert_ne!(ice.credential, "test-secret");
    }

    #[test]
    fn stores_survive_a_reload() {
        let (dir, store) = store();
        let call = store
            .invite("knight", "dame", CallKind::Voice, 1_000)
            .expect("invite");
        store
            .signal("knight", call.id, "offer", "v=0...", 1_001)
            .expect("offer");
        let reopened = CallStore::load_from_paths(
            dir.path().join("talk-calls.json"),
            dir.path().join("talk-signal.json"),
        )
        .expect("reopen");
        assert_eq!(reopened.latest_call_id().expect("latest"), call.id);
        assert_eq!(reopened.signal_for("dame", 0).expect("list").len(), 1);
    }
}
