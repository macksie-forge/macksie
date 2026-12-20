//! Local API bearer-token authentication.
//!
//! The private dashboard API on 127.0.0.1 used to trust "same machine"
//! outright. That trust is too broad: any local process, and any page a
//! browser opens on the internet (DNS rebinding / CSRF), can reach
//! 127.0.0.1:7331 and read or write this identity's data with no secret at
//! all. This module adds a per-Core bearer token:
//!
//! - 32 random bytes, URL-safe base64, created on first start and stored at
//!   mode 0600 in `<state-dir>/auth-token`, so no other local user can read
//!   it;
//! - required by the local router on every route except the dashboard page
//!   itself (which carries the token to its own JavaScript) and the plain
//!   health probes used by systemd and load balancers;
//! - rotatable at runtime via `POST /api/v1/auth/rotate` (which itself
//!   requires the current token).
//!
//! The LAN listener is deliberately NOT covered by this token: federation
//! peers authenticate with Ed25519 signatures, pairing uses a short-lived,
//! attempt-limited code, and a LAN-wide shared secret would both spread the
//! token beyond this machine and be weaker than the signatures it would
//! replace.

use crate::{error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use getrandom::fill;
use std::{
    collections::HashMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        Mutex, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// The name of the token file inside the state directory.
const AUTH_TOKEN_FILE: &str = "auth-token";

/// Number of random bytes that make up a token (256 bits of entropy).
const AUTH_TOKEN_BYTES: usize = 32;

/// Failures within the rate-limit window before the middleware starts
/// rejecting every attempt with 429 Too Many Requests. The local loopback
/// trust model means the only realistic source of rapid failures is a
/// compromised local process or a browser tab stuck in a retry loop —
/// ten is plenty to let a legitimate dashboard recover from a stale token
/// without letting a brute-forcer grind forever.
const AUTH_FAILURE_THRESHOLD: u64 = 10;

/// Window (seconds) over which failures accumulate. After the window
/// elapses without new failures, the counter resets and the next request
/// is allowed through.
const AUTH_FAILURE_WINDOW_SECONDS: u64 = 60;

/// Lifetime of a `--dev-dashboard` launch token: long enough to paste a URL
/// into a browser, short enough that the printed line is stale by the time
/// anyone else reads the terminal.
const DEV_LAUNCH_TTL_SECONDS: u64 = 120;

/// A bearer token. Cheap to clone and compare.
#[derive(Clone, Debug)]
pub struct AuthToken {
    value: String,
}

impl AuthToken {
    fn generate() -> AppResult<AuthToken> {
        let mut bytes = [0_u8; AUTH_TOKEN_BYTES];
        fill(&mut bytes).map_err(|error| format!("Could not generate auth token: {error}"))?;
        Ok(AuthToken {
            value: URL_SAFE_NO_PAD.encode(bytes),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }

    /// Verifies an `Authorization: Bearer <token>` header value in constant
    /// time, so an attacker can't learn the token a byte at a time.
    pub fn verify_header(&self, header: Option<&str>) -> bool {
        let Some(header) = header else {
            return false;
        };
        let Some(encoded) = header.strip_prefix("Bearer ") else {
            return false;
        };
        constant_time_eq(&self.value, encoded.trim())
    }
}

/// Constant-time string equality: same-length comparison that never short
/// circuits on the first differing byte.
fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (left, right) in a.bytes().zip(b.bytes()) {
        diff |= left ^ right;
    }
    diff == 0
}

/// Shared, mutable access to the local API token. The middleware reads it on
/// every request; the rotate route swaps it under the write lock.
pub struct AuthState {
    token: RwLock<AuthToken>,
    path: PathBuf,
    /// Count of failed auth attempts within the current window. Atomic so
    /// the middleware hot path can read without locking. `pub(crate)` for
    /// tests.
    pub(crate) recent_failures: AtomicU64,
    /// Wall-clock second at which the current failure window started.
    /// `Mutex<u64>` because the timestamp only changes on window reset.
    /// `pub(crate)` for tests that backdate the window.
    pub(crate) window_start: Mutex<u64>,
    /// The pending `--dev-dashboard` launch token, if one was minted this
    /// run. `None` in every production process: only a debug build can put
    /// a value here (see [`AuthState::enable_dev_dashboard`]).
    dev_launch: Mutex<Option<DevLaunch>>,
    /// Short-lived, route-scoped sessions for the IPTV WebView. These do not
    /// authorize the rest of the local API.
    iptv_sessions: Mutex<HashMap<String, u64>>,
}

/// A single-use, short-lived credential that lets the browser dashboard
/// bootstrap itself during development. It is not the bearer token: it is
/// exchanged for one exactly once, by presenting it on `GET /`.
struct DevLaunch {
    token: String,
    expires_at: u64,
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthState")
            .field("path", &self.path)
            .field(
                "recent_failures",
                &self.recent_failures.load(Ordering::Relaxed),
            )
            .finish_non_exhaustive()
    }
}

/// Outcome of an auth rate-limit check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimit {
    /// Request is allowed to proceed to header verification.
    Allowed,
    /// Too many recent failures — reject with 429. The `retry_after` value
    /// is the number of seconds until the window expires and the counter
    /// resets; suitable for the `Retry-After` response header.
    Rejected { retry_after: u64 },
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl AuthState {
    /// Loads the token from disk, generating and persisting a fresh one at
    /// mode 0600 if none exists yet.
    pub fn load_or_create(base_dir: Option<&Path>) -> AppResult<AuthState> {
        let path = state_dir(base_dir)?.join(AUTH_TOKEN_FILE);

        if path.exists() {
            let value = crate::state_seal::read_to_string(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            let value = value.trim().to_string();
            if value.is_empty() {
                return Err(format!(
                    "{} is empty — refusing to run with a blank token",
                    path.display()
                ));
            }
            return Ok(AuthState {
                token: RwLock::new(AuthToken { value }),
                path,
                recent_failures: AtomicU64::new(0),
                window_start: Mutex::new(now_seconds()),
                dev_launch: Mutex::new(None),
                iptv_sessions: Mutex::new(HashMap::new()),
            });
        }

        let token = AuthToken::generate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        write_token_file(&path, &token, true)?;
        println!("Created local API auth token: {}", path.display());

        Ok(AuthState {
            token: RwLock::new(token),
            path,
            recent_failures: AtomicU64::new(0),
            window_start: Mutex::new(now_seconds()),
            dev_launch: Mutex::new(None),
            iptv_sessions: Mutex::new(HashMap::new()),
        })
    }

    /// Mints the one-time launch token behind `macksie-core --dev-dashboard`,
    /// so a developer can still drive the browser dashboard now that the page
    /// no longer carries a bearer token.
    ///
    /// Release builds refuse: `cfg!(debug_assertions)` is false there, so a
    /// shipped binary has no code path that can put a value in `dev_launch`,
    /// and therefore none that can serve a token to page JavaScript.
    pub fn enable_dev_dashboard(&self) -> AppResult<String> {
        if !cfg!(debug_assertions) {
            return Err(
                "--dev-dashboard is available in debug builds only; this is a release build"
                    .to_string(),
            );
        }

        let mut bytes = [0_u8; AUTH_TOKEN_BYTES];
        fill(&mut bytes)
            .map_err(|error| format!("Could not generate dev launch token: {error}"))?;
        let token = URL_SAFE_NO_PAD.encode(bytes);

        *self.dev_launch.lock().expect("dev launch lock") = Some(DevLaunch {
            token: token.clone(),
            expires_at: now_seconds().saturating_add(DEV_LAUNCH_TTL_SECONDS),
        });

        Ok(token)
    }

    /// Redeems a launch token. Succeeds at most once per mint, and only
    /// inside the TTL — an expired or already-spent token is cleared and
    /// rejected, so a leaked terminal scrollback buys nothing.
    pub fn consume_dev_launch(&self, presented: &str) -> bool {
        let mut slot = self.dev_launch.lock().expect("dev launch lock");
        let Some(launch) = slot.as_ref() else {
            return false;
        };

        if now_seconds() > launch.expires_at {
            *slot = None;
            return false;
        }

        if !constant_time_eq(&launch.token, presented) {
            return false;
        }

        *slot = None;
        true
    }

    /// The current token, for rendering into the dashboard page.
    pub fn token(&self) -> AuthToken {
        self.token.read().expect("auth token read lock").clone()
    }

    /// Verifies a request's `Authorization` header against the current token.
    pub fn verify_header(&self, header: Option<&str>) -> bool {
        self.token().verify_header(header)
    }

    /// Creates a 30-minute browser credential scoped only to the IPTV
    /// catalog route. Call only from the bearer-authenticated IPTV page.
    pub fn create_iptv_session(&self) -> AppResult<String> {
        let token = AuthToken::generate()?.value;
        let now = now_seconds();
        let mut sessions = self.iptv_sessions.lock().expect("IPTV session lock");
        sessions.retain(|_, expires| *expires > now);
        if sessions.len() >= 512
            && let Some(oldest) = sessions
                .iter()
                .min_by_key(|(_, expires)| *expires)
                .map(|(token, _)| token.clone())
        {
            sessions.remove(&oldest);
        }
        sessions.insert(token.clone(), now.saturating_add(30 * 60));
        Ok(token)
    }

    /// Accepts a scoped IPTV session only while its short expiry is valid.
    pub fn verify_iptv_session(&self, token: &str) -> bool {
        let now = now_seconds();
        let mut sessions = self.iptv_sessions.lock().expect("IPTV session lock");
        sessions.retain(|_, expires| *expires > now);
        sessions.get(token).is_some_and(|expires| *expires > now)
    }

    /// Replaces the token with a fresh one and persists it at 0600. The old
    /// token stops working the moment this returns — no grace period, fail
    /// closed.
    pub fn rotate(&self) -> AppResult<AuthToken> {
        let replacement = AuthToken::generate()?;
        write_token_file(&self.path, &replacement, false)?;
        let mut current = self.token.write().expect("auth token write lock");
        *current = replacement.clone();
        Ok(replacement)
    }

    /// Checks the rate limit. Returns `Allowed` if the request may proceed
    /// to header verification; `Rejected { retry_after }` if the caller has
    /// burned too many attempts within the current window and should back
    /// off.
    pub fn check_rate_limit(&self) -> RateLimit {
        let now = now_seconds();
        let mut start = self.window_start.lock().expect("window lock");
        if now.saturating_sub(*start) >= AUTH_FAILURE_WINDOW_SECONDS {
            // Window has expired — reset counter and start a fresh window.
            self.recent_failures.store(0, Ordering::Relaxed);
            *start = now;
            return RateLimit::Allowed;
        }
        let failures = self.recent_failures.load(Ordering::Relaxed);
        if failures < AUTH_FAILURE_THRESHOLD {
            return RateLimit::Allowed;
        }
        let retry_after = AUTH_FAILURE_WINDOW_SECONDS.saturating_sub(now.saturating_sub(*start));
        RateLimit::Rejected {
            retry_after: retry_after.max(1),
        }
    }

    /// Records a failed auth attempt. The counter rolls over naturally inside
    /// `check_rate_limit` when the window expires.
    pub fn record_failure(&self) {
        self.recent_failures.fetch_add(1, Ordering::Relaxed);
    }

    /// A successful auth resets the failure counter. Legitimate clients
    /// rarely fail; a reset on success keeps a stale-dashboard retry storm
    /// from locking out the real owner once they rotate in a fresh token.
    pub fn record_success(&self) {
        self.recent_failures.store(0, Ordering::Relaxed);
    }
}

/// Writes the token file with mode 0600. With `create_new` the write fails
/// if the file already exists (the load-or-create path), so two Cores racing
/// to start can't silently overwrite each other's token.
fn write_token_file(path: &Path, token: &AuthToken, create_new: bool) -> AppResult<()> {
    let mut options = OpenOptions::new();
    options.mode(0o600).write(true);
    if create_new {
        options.create_new(true);
    } else {
        options.create(true).truncate(true);
    }

    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    writeln!(file, "{}", token.as_str())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    file.sync_all()
        .map_err(|error| format!("Could not flush {}: {error}", path.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn token_is_url_safe_base64_without_padding() {
        let token = AuthToken::generate().expect("generate token");
        let value = token.as_str();

        assert!(!value.is_empty());
        assert!(
            value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        );
        assert!(!value.contains('='));
    }

    #[test]
    fn header_verification_is_exact() {
        let token = AuthToken::generate().expect("generate token");
        let header = format!("Bearer {}", token.as_str());

        assert!(token.verify_header(Some(&header)));
        assert!(token.verify_header(Some(header.trim())));
        assert!(!token.verify_header(Some("")));
        assert!(!token.verify_header(Some(&format!("Bearer {} ", token.as_str().to_uppercase()))));
        assert!(!token.verify_header(Some("Token not-a-bearer")));
        assert!(!token.verify_header(Some("Basic dXNlcjpwYXNz")));
        assert!(!token.verify_header(None));

        let wrong = AuthToken::generate().expect("generate other token");
        assert!(!token.verify_header(Some(&format!("Bearer {}", wrong.as_str()))));
    }

    #[test]
    fn load_or_create_persists_at_0600() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create auth state");

        let path = directory.path().join(AUTH_TOKEN_FILE);
        let stored = crate::state_seal::read_to_string(&path).expect("read token file");
        assert_eq!(stored.trim(), state.token().as_str());

        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path)
            .expect("token metadata")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "token file must be readable only by the owner"
        );
    }

    #[test]
    fn load_or_create_reuses_existing_token() {
        let directory = tempdir().expect("temporary directory");
        let first = AuthState::load_or_create(Some(directory.path())).expect("create");
        let second = AuthState::load_or_create(Some(directory.path())).expect("reload");

        assert_eq!(first.token().as_str(), second.token().as_str());
    }

    #[test]
    fn rotation_invalidates_the_old_token_and_persists() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");
        let original = state.token().as_str().to_string();

        let rotated = state.rotate().expect("rotate token");
        assert_ne!(rotated.as_str(), original);
        assert!(!state.verify_header(Some(&format!("Bearer {original}"))));
        assert!(state.verify_header(Some(&format!("Bearer {}", rotated.as_str()))));

        let reloaded = AuthState::load_or_create(Some(directory.path())).expect("reload");
        assert_eq!(reloaded.token().as_str(), rotated.as_str());
    }

    #[test]
    fn blank_token_file_is_refused() {
        let directory = tempdir().expect("temporary directory");
        fs::write(directory.path().join(AUTH_TOKEN_FILE), "\n").expect("write blank token");

        let error = AuthState::load_or_create(Some(directory.path())).expect_err("expected error");
        assert!(error.contains("blank token"));
    }

    #[test]
    fn rate_limit_allows_when_no_failures() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");
        assert_eq!(state.check_rate_limit(), RateLimit::Allowed);
    }

    #[test]
    fn rate_limit_rejects_after_threshold_failures() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");

        for _ in 0..AUTH_FAILURE_THRESHOLD {
            state.record_failure();
        }
        match state.check_rate_limit() {
            RateLimit::Rejected { retry_after } => {
                assert!(retry_after > 0);
                assert!(retry_after <= AUTH_FAILURE_WINDOW_SECONDS);
            }
            RateLimit::Allowed => panic!("expected rejection after threshold failures"),
        }
    }

    #[test]
    fn rate_limit_allows_below_threshold() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");

        for _ in 0..(AUTH_FAILURE_THRESHOLD - 1) {
            state.record_failure();
        }
        assert_eq!(state.check_rate_limit(), RateLimit::Allowed);
    }

    #[test]
    fn rate_limit_resets_on_success() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");

        for _ in 0..AUTH_FAILURE_THRESHOLD {
            state.record_failure();
        }
        assert!(matches!(
            state.check_rate_limit(),
            RateLimit::Rejected { .. }
        ));

        state.record_success();
        assert_eq!(state.check_rate_limit(), RateLimit::Allowed);
    }

    #[test]
    fn rate_limit_resets_after_window_expires() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");

        // Backdate the window start so it appears expired.
        {
            let mut start = state.window_start.lock().expect("window lock");
            *start = now_seconds().saturating_sub(AUTH_FAILURE_WINDOW_SECONDS + 1);
        }
        for _ in 0..AUTH_FAILURE_THRESHOLD {
            state.record_failure();
        }
        // The counter should have been recorded, but the next check sees
        // an expired window and resets.
        assert_eq!(state.check_rate_limit(), RateLimit::Allowed);
        assert_eq!(state.recent_failures.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn rate_limit_retry_after_is_bounded() {
        let directory = tempdir().expect("temporary directory");
        let state = AuthState::load_or_create(Some(directory.path())).expect("create");

        for _ in 0..AUTH_FAILURE_THRESHOLD {
            state.record_failure();
        }
        if let RateLimit::Rejected { retry_after } = state.check_rate_limit() {
            // Just after the first failure, retry_after should be close to
            // the full window, but never more than the window itself.
            assert!(retry_after <= AUTH_FAILURE_WINDOW_SECONDS);
            assert!(retry_after >= 1);
        } else {
            panic!("expected rejection");
        }
    }
}
