//! The local API's Unix-domain socket — the desktop application's private
//! door into the Keep.
//!
//! Loopback TCP is not an authenticated channel. Any process on this host can
//! bind `127.0.0.1:7331`, and if it wins the race against the desktop
//! application, the application connects to it and hands over the bearer
//! token in an `Authorization` header. Nothing in TCP lets the client tell a
//! real Core from an impostor.
//!
//! A Unix socket closes that hole with the filesystem instead of with
//! cryptography: the path lives inside the 0700 state directory, the socket
//! node itself is 0600, and every accepted connection carries peer
//! credentials the kernel attests to and the peer cannot forge. A process
//! running as another user cannot reach the socket at all, and one running as
//! this user is already inside the trust boundary.

use crate::error::AppResult;
use axum::{extract::connect_info::Connected, serve::IncomingStream};
use std::{
    fs,
    os::unix::ffi::OsStrExt,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio::net::UnixListener;

/// The socket file's name inside the state directory.
pub(crate) const SOCKET_FILE: &str = "macksie-core.sock";

/// Where this Core's socket lives, given its state directory.
pub(crate) fn socket_path(state_dir: &Path) -> PathBuf {
    state_dir.join(SOCKET_FILE)
}

/// Binds the socket at 0600 and reports the uid that owns it — this process's
/// effective uid, since the kernel stamps the creator onto the new node.
///
/// Reading the owner back off the filesystem rather than calling `getuid()`
/// keeps this module free of FFI and `unsafe`: the value we want is exactly
/// "who owns this socket", which is what the connection check compares
/// against.
///
/// Returns `Ok(None)` when the socket path will not fit in
/// `sockaddr_un.sun_path` (108 bytes on Linux, including the terminating
/// NUL). The socket is an optimization over loopback TCP, not a requirement
/// — failing the whole process over an optional listener would turn a
/// container, CI scratch directory, or deep agent workspace into a hard
/// outage. Callers that receive `None` should log a warning and come up on
/// TCP alone. See `serve_socket` in `server.rs`, which already treats
/// `None` as "no socket, keep going".
pub(crate) fn bind(path: &Path) -> AppResult<Option<(UnixListener, u32)>> {
    // `sockaddr_un.sun_path` is 108 bytes on Linux, *including* the NUL
    // terminator. Leave a little headroom rather than skating right up to
    // the boundary, so a libc that counts differently does not bite us.
    const SUN_LEN_LINUX: usize = 108;
    const SAFETY_MARGIN: usize = 1;
    let path_bytes = std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).len();
    if path_bytes + SAFETY_MARGIN >= SUN_LEN_LINUX {
        eprintln!(
            "warning: socket path is {} bytes, exceeds AF_UNIX limit ({}); \
             skipping Unix socket and coming up on TCP only",
            path_bytes,
            SUN_LEN_LINUX - SAFETY_MARGIN
        );
        return Ok(None);
    }

    // A socket file left behind by a crashed run makes bind() fail with
    // EADDRINUSE even though nothing is listening. Removing it is safe only
    // because the state directory is 0700 — no other user could have placed
    // a file at this path for us to delete.
    if path.exists() {
        fs::remove_file(path)
            .map_err(|error| format!("Could not clear stale socket {}: {error}", path.display()))?;
    }

    let listener = UnixListener::bind(path)
        .map_err(|error| format!("Could not listen on {}: {error}", path.display()))?;

    // Bind honors the umask, so the mode is narrowed explicitly rather than
    // left to whatever the launching shell happened to set.
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;

    let owner_uid = fs::metadata(path)
        .map_err(|error| format!("Could not stat {}: {error}", path.display()))?
        .uid();

    Ok(Some((listener, owner_uid)))
}

/// The kernel-attested uid of the process at the other end of a connection.
///
/// This is `SO_PEERCRED`, which tokio already exposes safely through
/// [`UnixStream::peer_cred`](tokio::net::UnixStream::peer_cred) — so the
/// credential check needs no `libc` dependency, no `getsockopt` call, and no
/// `unsafe` block of our own.
///
/// `None` means the credentials could not be read, which is treated as a
/// rejection: fail closed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PeerUid(pub(crate) Option<u32>);

impl Connected<IncomingStream<'_, UnixListener>> for PeerUid {
    fn connect_info(stream: IncomingStream<'_, UnixListener>) -> Self {
        PeerUid(
            stream
                .io()
                .peer_cred()
                .ok()
                .map(|credentials| credentials.uid()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn binding_creates_a_0600_socket_owned_by_this_process() {
        let directory = TempDir::new().expect("temporary state directory");
        let path = socket_path(directory.path());

        let (_listener, owner_uid) = bind(&path)
            .expect("bind the socket")
            .expect("socket returned");

        let metadata = fs::metadata(&path).expect("stat the socket");
        assert_eq!(
            metadata.permissions().mode() & 0o777,
            0o600,
            "the socket must not be reachable by group or other"
        );
        assert_eq!(metadata.uid(), owner_uid);
    }

    #[tokio::test]
    async fn binding_replaces_a_socket_left_by_a_crashed_run() {
        let directory = TempDir::new().expect("temporary state directory");
        let path = socket_path(directory.path());

        let (first, _) = bind(&path).expect("first bind").expect("socket returned");
        drop(first);
        assert!(path.exists(), "a dropped listener leaves the node behind");

        let (_second, _) = bind(&path).expect("rebinding").expect("socket returned");
    }

    #[tokio::test]
    async fn binding_returns_none_when_path_exceeds_sun_len() {
        // Build a path that is guaranteed to exceed the 108-byte AF_UNIX
        // sun_path limit, without touching the real filesystem. The
        // deep directory does not need to exist — bind() must refuse
        // BEFORE attempting the system call.
        let mut deep = PathBuf::from("/tmp");
        for _ in 0..12 {
            deep = deep.join("xxxxxxxxxx");
        }
        let path = deep.join(SOCKET_FILE);
        assert!(
            path.as_os_str().len() > 110,
            "test precondition: path must exceed AF_UNIX limit"
        );

        let result = bind(&path).expect("bind must not return Err on a long path");
        assert!(
            result.is_none(),
            "bind() must return Ok(None) rather than Err when the path is too long"
        );
    }
}
