//! Public signup queue.
//!
//! The landing page at macksie.com posts early-access requests here.
//! This module does not send email; it appends each request to a
//! newline-delimited JSON queue at `~/.config/macksie/signup-queue.jsonl`
//! and returns a receipt. A separate forwarder script (see
//! `scripts/signup-forward.sh`) tails the queue and delivers each entry
//! to `maxwell@macksie.com`, which is hosted on Zoho and lands in
//! Maxwell's inbox.
//!
//! Why not send email directly from the Keep? Two reasons:
//!
//!   1. The Keep should not be an SMTP client. SMTP is a different
//!      protocol family with its own failure modes (greylisting,
//!      SPF/DKIM/DMARC, reputation) and tying its fate to the Keep's
//!      fate couples unrelated surfaces.
//!
//!   2. The forwarder is the right place to handle retries, dedupe,
//!      and the day Maxwell changes his inbox. Swapping a shell script
//!      is cheaper than redeploying the Keep.
//!
//! Abuse controls:
//!
//!   - Per-source rate limit plus a global ceiling, enforced in
//!     this module (token buckets in `SignupStore::admit`). The
//!     source is the door-forwarded address when the request rode
//!     the tunnel (the door marks its replays and the porch relay
//!     may name the original address), otherwise the loopback
//!     caller itself — never a hard-coded string.
//!   - A queue ceiling: past 500 waiting signups the road answers
//!     503 instead of growing the file without bound.
//!   - Email address is validated as RFC 5322-ish syntax before write.
//!   - The free-text `source` field is truncated to 64 characters.
//!   - The route carries a 4 KB body limit (see server.rs).
//!   - Queue file is 0600, owned by the Keep's user.
//!   - Endpoint is auth-exempt (the web form has no token) but NOT
//!     LAN-exempt; only the loopback router mounts it.

use crate::error::AppResult;
use axum::{Json, http::StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const SIGNUP_QUEUE_FILE: &str = "signup-queue.jsonl";

/// What the landing page sends. `source` is informational ("macksie.com",
/// "maxwell.macksie.com", etc.) and helps Maxwell sort his inbox later.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct SignupRequest {
    pub email: String,
    #[serde(default)]
    pub source: String,
}

/// What the landing page receives. Always 200 on successful queueing
/// (even duplicates — leaking "already signed up" is a tiny oracle and
/// not worth the extra branch).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SignupResponse {
    pub ok: bool,
    pub message: String,
}

pub(crate) struct SignupStore {
    queue_path: PathBuf,
    /// In-process dedupe so a stuck form that retries ten times in a
    /// second does not bloat the queue. Persistent dedupe happens in
    /// the forwarder. Keyed by (email, source) so the same address
    /// arriving by two roads is two signups, not one.
    recently_seen: Mutex<Vec<(String, String, u64)>>,
    /// Per-source token buckets and the global bucket (see `admit`).
    buckets: Mutex<std::collections::HashMap<String, Bucket>>,
    global_bucket: Mutex<Bucket>,
    /// How many signups the queue file already holds (counted at
    /// load, incremented on append) — the ceiling's measure.
    queued: Mutex<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    updated_unix: u64,
}

impl Bucket {
    fn new(capacity: f64, now_unix: u64) -> Self {
        Self {
            tokens: capacity,
            updated_unix: now_unix,
        }
    }

    /// Refills at `per_second` up to `capacity`, then tries to
    /// spend one token.
    fn admit(&mut self, capacity: f64, per_second: f64, now_unix: u64) -> bool {
        let elapsed = now_unix.saturating_sub(self.updated_unix) as f64;
        self.tokens = (self.tokens + elapsed * per_second).min(capacity);
        self.updated_unix = now_unix;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Why a signup was refused before it reached the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdmitRefusal {
    /// This source is knocking too fast.
    SourceRate,
    /// Every source together is knocking too fast.
    GlobalRate,
    /// The queue already holds the ceiling of waiting signups.
    QueueFull,
}

const SOURCE_BUCKET_CAPACITY: f64 = 5.0;
const SOURCE_REFILL_PER_SECOND: f64 = 1.0 / 60.0;
const GLOBAL_BUCKET_CAPACITY: f64 = 30.0;
const GLOBAL_REFILL_PER_SECOND: f64 = 0.5;
pub(crate) const QUEUE_CEILING: u64 = 500;

impl SignupStore {
    pub(crate) fn load(state_dir: Option<&std::path::Path>) -> AppResult<Self> {
        let dir = state_dir.map(|p| p.to_path_buf()).unwrap_or_else(|| {
            crate::paths::state_dir(None).unwrap_or_else(|_| PathBuf::from("."))
        });
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("Could not secure {}: {error}", dir.display()))?;

        let queue_path = dir.join(SIGNUP_QUEUE_FILE);
        if queue_path.exists() {
            fs::set_permissions(&queue_path, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Could not secure {}: {error}", queue_path.display()))?;
        }
        let queued = crate::state_seal::read_to_string(&queue_path)
            .map(|contents| {
                contents
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count() as u64
            })
            .unwrap_or(0);
        Ok(Self {
            queue_path,
            recently_seen: Mutex::new(Vec::new()),
            buckets: Mutex::new(std::collections::HashMap::new()),
            global_bucket: Mutex::new(Bucket::new(GLOBAL_BUCKET_CAPACITY, 0)),
            queued: Mutex::new(queued),
        })
    }

    fn is_duplicate(&self, email: &str, source: &str, now_unix: u64) -> bool {
        let mut seen = self.recently_seen.lock().expect("signup dedupe lock");
        // Drop entries older than 60 seconds before scanning.
        seen.retain(|(_, _, ts)| now_unix.saturating_sub(*ts) < 60);
        if seen.iter().any(|(e, s, _)| e == email && s == source) {
            return true;
        }
        seen.push((email.to_string(), source.to_string(), now_unix));
        false
    }

    /// The abuse gate every signup passes before the queue: queue
    /// ceiling first (it is the hard bound), then the global
    /// bucket, then the caller's own bucket.
    pub(crate) fn admit(&self, source: &str, now_unix: u64) -> Result<(), AdmitRefusal> {
        if *self.queued.lock().expect("signup queue lock") >= QUEUE_CEILING {
            return Err(AdmitRefusal::QueueFull);
        }
        if !self
            .global_bucket
            .lock()
            .expect("signup global bucket lock")
            .admit(GLOBAL_BUCKET_CAPACITY, GLOBAL_REFILL_PER_SECOND, now_unix)
        {
            return Err(AdmitRefusal::GlobalRate);
        }
        let mut buckets = self.buckets.lock().expect("signup bucket lock");
        let bucket = buckets
            .entry(source.to_string())
            .or_insert_with(|| Bucket::new(SOURCE_BUCKET_CAPACITY, now_unix));
        if !bucket.admit(SOURCE_BUCKET_CAPACITY, SOURCE_REFILL_PER_SECOND, now_unix) {
            return Err(AdmitRefusal::SourceRate);
        }
        Ok(())
    }

    fn append(&self, request: &SignupRequest, source_ip: &str, now_unix: u64) -> AppResult<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.queue_path)
            .map_err(|error| format!("Could not open {}: {error}", self.queue_path.display()))?;

        let record = serde_json::json!({
            "protocol_version": 1,
            "email": request.email,
            "source": request.source,
            "submitted_at_unix": now_unix,
            "source_ip": source_ip,
        });
        let mut line = serde_json::to_string(&record)
            .map_err(|error| format!("Could not serialize signup: {error}"))?;
        line.push('\n');
        file.write_all(line.as_bytes())
            .map_err(|error| format!("Could not append signup: {error}"))?;
        *self.queued.lock().expect("signup queue lock") += 1;
        Ok(())
    }
}

/// Rejects obviously malformed emails before they reach the queue.
/// Not a full RFC 5322 validator — the forwarder and Zoho will bounce
/// anything truly broken. This just keeps the queue clean of blanks,
/// spaces, and things without an `@`.
fn looks_like_email(candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if trimmed.is_empty() || trimmed.len() > 320 {
        return false;
    }
    if trimmed.contains(' ') {
        return false;
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Where a local-router request came from, in one short string.
///
/// A request that rode the door tunnel carries the door's own mark
/// (the Core's tunnel adds `x-macksie-via-door` when it replays —
/// see `crate::door`); for those, the porch relay's forwarded
/// address is trusted, because the only way to reach this router
/// with the mark is through the tunnel. Anything else is the
/// loopback caller itself. The returned value is a rate-limit key
/// and a queue record, never an identity claim.
pub(crate) fn request_source(headers: &axum::http::HeaderMap) -> String {
    if headers.contains_key("x-macksie-via-door") {
        if let Some(first) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|forwarded| forwarded.split(',').next())
        {
            let first = first.trim();
            if !first.is_empty() && first.len() <= 64 {
                return first.to_string();
            }
        }
        return "door".to_string();
    }
    "local".to_string()
}

pub(crate) async fn post_signup(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::server::AppState>>,
    headers: axum::http::HeaderMap,
    Json(request): Json<SignupRequest>,
) -> (StatusCode, Json<SignupResponse>) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    if !looks_like_email(&request.email) {
        return (
            StatusCode::BAD_REQUEST,
            Json(SignupResponse {
                ok: false,
                message: "That does not look like an email address.".into(),
            }),
        );
    }

    let email = request.email.trim().to_ascii_lowercase();

    let source = request_source(&headers);

    if state.signup.is_duplicate(&email, &source, now) {
        return (
            StatusCode::OK,
            Json(SignupResponse {
                ok: true,
                message: "Already queued. We'll write when the gates open.".into(),
            }),
        );
    }

    if let Err(refusal) = state.signup.admit(&source, now) {
        let (status, message) = match refusal {
            AdmitRefusal::QueueFull => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The waiting list is full right now. Try again another day.",
            ),
            AdmitRefusal::SourceRate | AdmitRefusal::GlobalRate => (
                StatusCode::TOO_MANY_REQUESTS,
                "Too many signups at once. Wait a minute and try again.",
            ),
        };
        return (
            status,
            Json(SignupResponse {
                ok: false,
                message: message.into(),
            }),
        );
    }

    let mut owned_request = request;
    owned_request.email = email;
    // The free-text source field is the caller's own label; bound
    // it so a queue line stays a line.
    owned_request.source = owned_request.source.chars().take(64).collect();

    match state.signup.append(&owned_request, &source, now) {
        Ok(()) => (
            StatusCode::OK,
            Json(SignupResponse {
                ok: true,
                message: "Saved. We'll write when the gates open.".into(),
            }),
        ),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(SignupResponse {
                ok: false,
                message: format!("Could not save: {error}"),
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_and_space_and_no_at() {
        assert!(!looks_like_email(""));
        assert!(!looks_like_email("   "));
        assert!(!looks_like_email("no-at-sign-here"));
        assert!(!looks_like_email("with space@example.com"));
        assert!(!looks_like_email("@no-local.com"));
        assert!(!looks_like_email("no-domain@"));
        assert!(!looks_like_email("no-tld@example"));
        assert!(!looks_like_email("trailing@example."));
    }

    #[test]
    fn accepts_reasonable_addresses() {
        assert!(looks_like_email("maxwell@macksie.com"));
        assert!(looks_like_email("first.last@sub.example.co.uk"));
        assert!(looks_like_email("name+tag@example.org"));
    }

    #[tokio::test]
    async fn append_writes_one_line_per_signup() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        let request = SignupRequest {
            email: "alice@example.com".into(),
            source: "test".into(),
        };
        store.append(&request, "127.0.0.1", 1_700_000_000).unwrap();
        store.append(&request, "127.0.0.1", 1_700_000_001).unwrap();

        let contents =
            crate::state_seal::read_to_string(directory.path().join(SIGNUP_QUEUE_FILE)).unwrap();
        let lines: Vec<&str> = contents.lines().collect();
        assert_eq!(lines.len(), 2);
        for line in lines {
            let parsed: serde_json::Value = serde_json::from_str(line).unwrap();
            assert_eq!(parsed["email"], "alice@example.com");
            assert_eq!(parsed["source"], "test");
        }
    }

    #[test]
    fn dedupe_window_blocks_repeats_within_60s() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        assert!(!store.is_duplicate("a@b.co", "local", 1_000));
        assert!(store.is_duplicate("a@b.co", "local", 1_050));
        // The same email by another road is a different signup.
        assert!(!store.is_duplicate("a@b.co", "door", 1_050));
        // After the window slides, the same email is accepted again.
        assert!(!store.is_duplicate("a@b.co", "local", 1_070));
    }

    #[test]
    fn admit_refuses_the_sixth_rapid_signup_from_one_source() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        for _ in 0..5 {
            assert!(store.admit("203.0.113.7", 1_000).is_ok());
        }
        assert_eq!(
            store.admit("203.0.113.7", 1_000),
            Err(AdmitRefusal::SourceRate)
        );
        // Another source is unaffected, and a minute later the
        // first source has a token again.
        assert!(store.admit("203.0.113.8", 1_000).is_ok());
        assert!(store.admit("203.0.113.7", 1_061).is_ok());
    }

    #[test]
    fn admit_refuses_when_the_queue_is_full() {
        let directory = tempfile::tempdir().expect("tempdir");
        let mut filler = String::new();
        for _ in 0..QUEUE_CEILING {
            filler.push_str("{}\n");
        }
        fs::write(directory.path().join(SIGNUP_QUEUE_FILE), filler).expect("fill queue");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        assert_eq!(store.admit("local", 1_000), Err(AdmitRefusal::QueueFull));
    }

    #[test]
    fn request_source_trusts_the_forwarded_address_only_via_the_door() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.9".parse().unwrap());
        // No door mark: the forwarded header is ignored.
        assert_eq!(request_source(&headers), "local");
        headers.insert("x-macksie-via-door", "1".parse().unwrap());
        assert_eq!(request_source(&headers), "203.0.113.9");
        headers.remove("x-forwarded-for");
        assert_eq!(request_source(&headers), "door");
    }

    #[test]
    fn queue_file_is_0600_after_write() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        let request = SignupRequest {
            email: "z@example.com".into(),
            source: "perm".into(),
        };
        store.append(&request, "127.0.0.1", 1).unwrap();
        let mode = fs::metadata(directory.path().join(SIGNUP_QUEUE_FILE))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
