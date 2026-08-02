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
//!   - Per-IP rate limit (shared with the existing LAN limiter class).
//!   - Email address is validated as RFC 5322-ish syntax before write.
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
    #[serde(default)]
    pub submitted_at_unix: u64,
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
    /// the forwarder.
    recently_seen: Mutex<Vec<(String, u64)>>,
}

impl SignupStore {
    pub(crate) fn load(state_dir: Option<&std::path::Path>) -> AppResult<Self> {
        let dir = state_dir
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| crate::paths::state_dir(None).unwrap_or_else(|_| PathBuf::from(".")));
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("Could not secure {}: {error}", dir.display()))?;

        let queue_path = dir.join(SIGNUP_QUEUE_FILE);
        if queue_path.exists() {
            fs::set_permissions(&queue_path, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Could not secure {}: {error}", queue_path.display()))?;
        }
        Ok(Self {
            queue_path,
            recently_seen: Mutex::new(Vec::new()),
        })
    }

    fn is_duplicate(&self, email: &str, now_unix: u64) -> bool {
        let mut seen = self.recently_seen.lock().expect("signup dedupe lock");
        // Drop entries older than 60 seconds before scanning.
        seen.retain(|(_, ts)| now_unix.saturating_sub(*ts) < 60);
        if seen.iter().any(|(e, _)| e == email) {
            return true;
        }
        seen.push((email.to_string(), now_unix));
        false
    }

    fn append(&self, request: &SignupRequest, source_ip: &str, now_unix: u64) -> AppResult<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.queue_path)
            .map_err(|error| {
                format!(
                    "Could not open {}: {error}",
                    self.queue_path.display()
                )
            })?;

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

pub(crate) async fn post_signup(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::server::AppState>>,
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

    if state.signup.is_duplicate(&email, now) {
        return (
            StatusCode::OK,
            Json(SignupResponse {
                ok: true,
                message: "Already queued. We'll write when the gates open.".into(),
            }),
        );
    }

    let mut owned_request = request;
    owned_request.email = email;

    // Source IP is not extracted here; the Keep already runs behind the
    // loopback interface and connection-level rate limiting catches
    // floods before they reach the handler. If the route is ever
    // exposed on a wider listener, reintroduce ConnectInfo<SocketAddr>
    // and pass the IP through.
    match state.signup.append(&owned_request, "loopback", now) {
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
            submitted_at_unix: 0,
        };
        store.append(&request, "127.0.0.1", 1_700_000_000).unwrap();
        store.append(&request, "127.0.0.1", 1_700_000_001).unwrap();

        let contents = fs::read_to_string(directory.path().join(SIGNUP_QUEUE_FILE)).unwrap();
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
        assert!(!store.is_duplicate("a@b.co", 1_000));
        assert!(store.is_duplicate("a@b.co", 1_050));
        // After the window slides, the same email is accepted again.
        assert!(!store.is_duplicate("a@b.co", 1_070));
    }

    #[test]
    fn queue_file_is_0600_after_write() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = SignupStore::load(Some(directory.path())).expect("load store");
        let request = SignupRequest {
            email: "z@example.com".into(),
            source: "perm".into(),
            submitted_at_unix: 0,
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
