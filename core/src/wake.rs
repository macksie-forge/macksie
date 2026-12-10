//! Push/wake — the second wake channel (RESEARCH-REFRESH-2026-11-27
//! §1.4: two wake channels, not one; FCM is refused on principle).
//!
//! When a Talk message lands, the Core publishes a content-free
//! wake to a self-hosted ntfy (see `CoreConfig::wake_base_url`):
//! a POST to the recipient's topic whose whole body is
//! `talk:<newest message id>`. No message content, no sender name,
//! nothing about the words at all — ntfy learns only that a word
//! waits, and roughly when. The member's phone holds a
//! subscription to its own topic; a wake tells it to come and
//! fetch the words from the Core itself, through the door, with
//! its session — the wake is a knock, never a letter.
//!
//! The topic is unguessable and per member: the first
//! [`TOPIC_HEX_CHARS`] hex characters of the SHA-256 of the
//! member's wake secret (see `Account::wake_secret` in
//! `crate::accounts`), under a fixed prefix. The secret is drawn
//! once per member and revealed only to that member's own
//! session, through `/api/v1/accounts/me`; the phone derives the
//! same topic locally with the same rule (the Android codec
//! carries the identical test vector, so the two sides cannot
//! drift apart silently).
//!
//! A wake is a courtesy, never a dependency: publishing is
//! fire-and-forget, a failure is logged and forgotten, and a
//! send NEVER fails because the wake server is down. The words
//! live in the Core; the worst a dead ntfy can do is leave them
//! waiting until the member opens Talk — which is exactly the
//! honest limit the phone speaks on its Wake panel.

use sha2::{Digest, Sha256};

/// Every wake topic begins with this, so a shared ntfy can carry
/// other tenants without the house's topics blending in.
pub const TOPIC_PREFIX: &str = "mk-talk-";

/// How much of the secret's hash names the topic: 32 hex
/// characters, 128 bits — far beyond guessing, short enough to
/// read aloud in a pinch.
pub const TOPIC_HEX_CHARS: usize = 32;

/// The one derivation, spoken identically by the Core and the
/// phone: SHA-256 of the secret's UTF-8 bytes, hex, first
/// [`TOPIC_HEX_CHARS`] characters, under [`TOPIC_PREFIX`].
pub fn topic_for_secret(secret: &str) -> String {
    let digest = Sha256::digest(secret.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!("{TOPIC_PREFIX}{}", &hex[..TOPIC_HEX_CHARS])
}

/// The whole of a wake: the word `talk`, a colon, and the newest
/// message id — the phone compares it against what it already
/// holds and fetches only if it is news. Nothing else ever rides
/// a wake: no words, no names.
pub fn wake_payload(latest_id: u64) -> String {
    format!("talk:{latest_id}")
}

/// The Hunt's knock: the word `hunt` and the case's number —
/// the founders are told the moment a Hunt case stands, and
/// the knock carries exactly that and no more: no words, no
/// names, no category. The case itself waits in the Core's
/// ledger, behind the founder's own session.
pub fn hunt_payload(case_id: u64) -> String {
    format!("hunt:{case_id}")
}

/// The call wake: the word `call`, a colon, and the call's id.
/// Same discipline as the Talk wake — no kind, no name, nothing
/// about who is calling; the phone comes to the Core with its
/// session to learn that. A phone that hears `call:` where it
/// expected words loses nothing: the invitation stands in the
/// Core for its whole ring window either way.
pub fn call_payload(call_id: u64) -> String {
    format!("call:{call_id}")
}

/// The Bank's multisig knock: the word `bank` and the trigger's
/// name — the founders are told the moment the pot crosses the
/// sheet's §7 line, and the knock carries exactly that and no
/// more: no balance, no price, no figures at all. The reading
/// itself waits in the Core, behind the founder's own session.
pub fn bank_multisig_payload() -> String {
    "bank:multisig".to_string()
}

/// The Bank's Split knock (EXPANSION §12): the same discipline
/// as the multisig knock — the fact of the milestone, never
/// its size.
pub fn bank_split_payload() -> String {
    "bank:split".to_string()
}

/// The meeting knock: the word `meeting` and the room's id —
/// the same discipline as the call wake: no room name, no host
/// name, nothing about who is meeting; the phone comes to the
/// Core with its session to learn that.
pub fn meeting_payload(room_id: &str) -> String {
    format!("meeting:{room_id}")
}

/// The planner's reminder knock: the word `reminder` and the
/// word `due` — the same content-free discipline as every
/// other knock. No item words, no list name, no due time; the
/// member's phone comes to the Core with its session to read
/// the planner and learn what is due.
pub fn reminder_payload() -> String {
    "reminder:due".to_string()
}

/// The Field's knock for an opened waystone: the word `game`
/// and the stone's fate — no place, no name, no words of the
/// gift. The planter's own game view names the opener; the
/// knock only says a gift was received.
pub fn game_stone_payload() -> String {
    "game:stone".to_string()
}

/// The Field's knock for a rendezvous ask: the same discipline
/// — the fact of the ask, never who or where. The asked member
/// learns the rest behind their own session.
pub fn game_meet_payload() -> String {
    "game:meet".to_string()
}

/// The Core's hand on the ntfy doorbell. Holds only the
/// configured base URL; `None` (the default) means the house
/// publishes no wakes at all.
/// Whether the house's wake server stands, as the status road
/// reports it (app-gaps brief 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WakeState {
    /// No wake server is configured on this house.
    NotSetUp,
    /// The server answers its health path and accepts the key.
    Answering,
    /// The server answers but refuses the Core's key (401/403):
    /// the lock-down and the Core disagree.
    KeyNotAccepted,
    /// The server does not answer.
    NotAnswering,
}

#[derive(Clone, Debug, Default)]
pub struct WakePublisher {
    /// The probe's cache: one probe per minute (asked_at_unix,
    /// state), so a status face cannot knock the server about.
    probe_cache: std::sync::Arc<std::sync::Mutex<Option<(u64, WakeState)>>>,
    base_url: Option<String>,
    auth_token: Option<String>,
}

impl WakePublisher {
    pub fn new(base_url: Option<String>) -> Self {
        Self::with_auth(base_url, None)
    }

    /// A publisher that also holds the wake house's credential:
    /// every knock is presented with it. The credential belongs
    /// to the node alone — it is never handed to a member session
    /// (see `auth_token`) and never logged.
    pub fn with_auth(base_url: Option<String>, auth_token: Option<String>) -> Self {
        Self {
            probe_cache: std::sync::Arc::new(std::sync::Mutex::new(None)),
            base_url: base_url.map(|url| url.trim_end_matches('/').to_string()),
            auth_token: auth_token.filter(|token| !token.trim().is_empty()),
        }
    }

    /// A publisher that publishes nothing — the shape every test
    /// state and every unconfigured house takes.
    pub fn disabled() -> Self {
        Self::default()
    }

    pub fn enabled(&self) -> bool {
        self.base_url.is_some()
    }

    /// The configured ntfy base, as `/api/v1/accounts/me` reports
    /// it to the member's own phone so the phone subscribes where
    /// the Core publishes.
    pub fn base_url(&self) -> Option<&str> {
        self.base_url.as_deref()
    }

    /// The wake house's credential. It is the NODE's key to its
    /// ntfy house and is never handed to a member session: an
    /// earlier shape returned it from `/api/v1/accounts/me`,
    /// which put the one node-wide credential in every member's
    /// hands. Nothing consumed it there (checked: no client reads
    /// the field), so the field is gone. If a phone one day needs
    /// subscribe auth, the shape to build is a credential scoped
    /// to the member's own topic — never this one.
    pub fn auth_token(&self) -> Option<&str> {
        self.auth_token.as_deref()
    }

    /// Probe the wake server WITHOUT publishing anything: a GET
    /// on ntfy's health path, the house's own bearer presented,
    /// three seconds at most, cached for a minute. A 401/403 is
    /// its own state — the server stands, but the Core's key is
    /// not accepted there. The answer never carries the URL, the
    /// token, or any topic.
    pub async fn probe(&self, http: &reqwest::Client, now: u64) -> WakeState {
        if !self.enabled() {
            return WakeState::NotSetUp;
        }
        if let Some((asked_at, state)) = *self.probe_cache.lock().expect("wake probe cache lock") {
            if now.saturating_sub(asked_at) < 60 {
                return state;
            }
        }
        let base = self.base_url.as_deref().unwrap_or_default();
        let mut request = http
            .get(format!("{base}/v1/health"))
            .timeout(std::time::Duration::from_secs(3));
        if let Some(token) = &self.auth_token {
            request = request.bearer_auth(token);
        }
        let state = match request.send().await {
            Ok(response) if response.status().is_success() => WakeState::Answering,
            Ok(response)
                if response.status() == reqwest::StatusCode::UNAUTHORIZED
                    || response.status() == reqwest::StatusCode::FORBIDDEN =>
            {
                WakeState::KeyNotAccepted
            }
            Ok(_) => WakeState::NotAnswering,
            Err(_) => WakeState::NotAnswering,
        };
        *self.probe_cache.lock().expect("wake probe cache lock") = Some((now, state));
        state
    }

    /// Knock once. Never fails the caller: every outcome other
    /// than a clean acceptance is a line in the log and nothing
    /// more. `Cache: no` asks ntfy not to keep the wake — a wake
    /// is a moment, not a record; a phone that was asleep through
    /// it loses nothing, because the words themselves wait in
    /// the Core's Talk store, not in the wake.
    pub async fn publish(&self, http: &reqwest::Client, topic: &str, latest_id: u64) {
        self.publish_payload(http, topic, &wake_payload(latest_id))
            .await;
    }

    /// Knock once with a spoken payload — the Hunt's
    /// knock (see [`hunt_payload`]) and the call wake
    /// (see [`call_payload`]) ride the same doorbell as
    /// Talk's. Same courtesy rules: fire-and-forget,
    /// logged and forgotten on any failure.
    pub async fn publish_payload(&self, http: &reqwest::Client, topic: &str, payload: &str) {
        let Some(base) = &self.base_url else {
            return;
        };
        let url = format!("{base}/{topic}");
        let request = http.post(&url).header("Cache", "no");
        let request = match &self.auth_token {
            Some(token) => request.bearer_auth(token),
            None => request,
        };
        let outcome = request
            .body(payload.to_string())
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await;
        match outcome {
            Ok(response) if response.status().is_success() => {}
            Ok(response) => {
                eprintln!(
                    "wake: ntfy at {base} answered {} to a Talk wake; the words wait in the Core regardless",
                    response.status()
                );
            }
            Err(error) => {
                eprintln!(
                    "wake: ntfy at {base} unreachable ({error}); the words wait in the Core regardless"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared vector: the Android codec's tests carry this
    /// exact pair, so a drift on either side fails a test there
    /// or here, never silently in production.
    #[test]
    fn topic_derivation_matches_the_shared_vector() {
        assert_eq!(
            topic_for_secret("wake-test-secret"),
            "mk-talk-b1c7c1a1b56e9a82d40aa9063835edcc"
        );
    }

    #[test]
    fn topics_are_unguessable_shaped_and_distinct() {
        let a = topic_for_secret("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        let b = topic_for_secret("BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB");
        assert!(a.starts_with(TOPIC_PREFIX));
        assert_eq!(a.len(), TOPIC_PREFIX.len() + TOPIC_HEX_CHARS);
        assert_ne!(a, b);
        // The secret itself never appears in its topic.
        assert!(!a.contains("AAAAAAAA"));
    }

    #[test]
    fn payload_is_only_the_word_and_the_id() {
        assert_eq!(wake_payload(41), "talk:41");
        assert_eq!(wake_payload(0), "talk:0");
    }

    #[test]
    fn reminder_payload_carries_no_words() {
        assert_eq!(reminder_payload(), "reminder:due");
        // No room in it for an item's words or a list's name.
        assert!(!reminder_payload().contains(' '));
    }

    #[test]
    fn bank_payloads_carry_no_figures() {
        assert_eq!(bank_multisig_payload(), "bank:multisig");
        assert_eq!(bank_split_payload(), "bank:split");
        // No room in either for a balance or a price.
        assert!(!bank_multisig_payload().contains(|c: char| c.is_ascii_digit()));
        assert!(!bank_split_payload().contains(|c: char| c.is_ascii_digit()));
    }

    #[test]
    fn game_payloads_carry_no_place_or_name() {
        assert_eq!(game_stone_payload(), "game:stone");
        assert_eq!(game_meet_payload(), "game:meet");
        // No room in either for a coordinate, a name, or a word
        // of any gift.
        assert!(!game_stone_payload().contains(|c: char| c.is_ascii_digit()));
        assert!(!game_meet_payload().contains(|c: char| c.is_ascii_digit()));
    }

    #[test]
    fn hunt_payload_is_only_the_word_and_the_case() {
        assert_eq!(hunt_payload(7), "hunt:7");
        // No room in it for a name or a word of the content.
        assert!(!hunt_payload(7).contains(' '));
    }

    #[test]
    fn a_publisher_holds_its_house_credential_without_speaking_it() {
        let locked = WakePublisher::with_auth(
            Some("https://wake.example".to_string()),
            Some("the-house-key".to_string()),
        );
        assert_eq!(locked.auth_token(), Some("the-house-key"));
        // A blank token is no token at all.
        let blank = WakePublisher::with_auth(
            Some("https://wake.example".to_string()),
            Some("  ".to_string()),
        );
        assert_eq!(blank.auth_token(), None);
        // The plain constructor stays credential-free.
        let open = WakePublisher::new(Some("https://wake.example".to_string()));
        assert_eq!(open.auth_token(), None);
    }

    #[test]
    fn a_disabled_publisher_is_quiet_and_honest_about_it() {
        let publisher = WakePublisher::disabled();
        assert!(!publisher.enabled());
        assert_eq!(publisher.base_url(), None);
        let configured = WakePublisher::new(Some("http://127.0.0.1:8080/".to_string()));
        assert!(configured.enabled());
        // A trailing slash is the config author's, not the URL's.
        assert_eq!(configured.base_url(), Some("http://127.0.0.1:8080"));
    }
}
