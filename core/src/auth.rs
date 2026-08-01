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
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::RwLock,
};

/// The name of the token file inside the state directory.
const AUTH_TOKEN_FILE: &str = "auth-token";

/// Number of random bytes that make up a token (256 bits of entropy).
const AUTH_TOKEN_BYTES: usize = 32;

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
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthState")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl AuthState {
    /// Loads the token from disk, generating and persisting a fresh one at
    /// mode 0600 if none exists yet.
    pub fn load_or_create(base_dir: Option<&Path>) -> AppResult<AuthState> {
        let path = state_dir(base_dir)?.join(AUTH_TOKEN_FILE);

        if path.exists() {
            let value = fs::read_to_string(&path)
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
        })
    }

    /// The current token, for rendering into the dashboard page.
    pub fn token(&self) -> AuthToken {
        self.token.read().expect("auth token read lock").clone()
    }

    /// Verifies a request's `Authorization` header against the current token.
    pub fn verify_header(&self, header: Option<&str>) -> bool {
        self.token().verify_header(header)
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
        let stored = fs::read_to_string(&path).expect("read token file");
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
}
