//! How the desktop application reaches its Core.
//!
//! The old answer was "connect to 127.0.0.1:7331 and trust whatever
//! answers". That is the port-binding attack: any process on this host can
//! bind the port first, and the application then sends it the bearer token in
//! an `Authorization` header. Nothing about TCP lets the client tell a real
//! Core from an impostor.
//!
//! The new answer is the Unix socket Core opens at `<state-dir>/macksie-core.sock`.
//! An impostor cannot create it: the state directory is 0700 and owned by this
//! user, so nothing running as anyone else can put a socket there, and
//! anything running as *this* user is already inside the trust boundary. The
//! checks below verify the node is a socket, is 0600, and is owned by us
//! before a single byte of token goes across it.
//!
//! TCP remains reachable only behind `MACKSIE_FORCE_TCP=1`, for development
//! against a Core whose state directory this app cannot see. It is never a
//! silent fallback — if the socket is missing, the UI says so.

use std::{
    io::ErrorKind,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use tokio::net::UnixStream;

/// Environment escape hatch for development against a Core this app cannot
/// see on disk. Opt-in only.
pub const FORCE_TCP_ENV: &str = "MACKSIE_FORCE_TCP";

/// Where a request should go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transport {
    /// The authenticated-by-construction path.
    Socket(PathBuf),
    /// Loopback TCP, only ever chosen explicitly.
    Tcp,
}

/// Why a socket candidate was not acceptable. Kept separate from a plain
/// `None` so the UI can say something true about what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocketRejection {
    Missing,
    NotASocket,
    TooPermissive(u32),
    ForeignOwner { owner: u32, expected: u32 },
}

/// This process's uid, read from `/proc/self` rather than `getuid()` so the
/// desktop app needs no libc dependency and no `unsafe` block.
pub fn current_uid() -> Result<u32, String> {
    std::fs::metadata("/proc/self")
        .map(|metadata| metadata.uid())
        .map_err(|error| format!("Could not determine this process's uid: {error}"))
}

/// Decides whether one candidate socket may be trusted.
pub fn inspect_socket(path: &Path, expected_uid: u32) -> Result<(), SocketRejection> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(SocketRejection::Missing);
        }
        Err(_) => return Err(SocketRejection::Missing),
    };

    if !metadata.file_type().is_socket() {
        return Err(SocketRejection::NotASocket);
    }

    let mode = metadata.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(SocketRejection::TooPermissive(mode));
    }

    if metadata.uid() != expected_uid {
        return Err(SocketRejection::ForeignOwner {
            owner: metadata.uid(),
            expected: expected_uid,
        });
    }

    Ok(())
}

/// Picks the transport for this request. Socket candidates are tried in
/// order; TCP is returned only when explicitly forced.
pub fn choose(
    candidates: &[PathBuf],
    forced_tcp: bool,
    expected_uid: u32,
) -> Result<Transport, String> {
    if forced_tcp {
        return Ok(Transport::Tcp);
    }

    // Report on the most specific complaint available: a socket that exists
    // but looks wrong is worth naming, while "not there yet" is the ordinary
    // startup case.
    let mut complaint: Option<(PathBuf, SocketRejection)> = None;
    for candidate in candidates {
        match inspect_socket(candidate, expected_uid) {
            Ok(()) => return Ok(Transport::Socket(candidate.clone())),
            Err(rejection) => {
                let more_specific = !matches!(rejection, SocketRejection::Missing);
                if complaint.is_none() || more_specific {
                    complaint = Some((candidate.clone(), rejection));
                }
            }
        }
    }

    Err(match complaint {
        None => "The desktop app has no socket path to try — Core state directory is unknown."
            .to_string(),
        Some((path, SocketRejection::Missing)) => format!(
            "Macksie Core is not listening on {} yet. Waiting for it to start.",
            path.display()
        ),
        Some((path, SocketRejection::NotASocket)) => format!(
            "{} exists but is not a socket — refusing to send credentials to it.",
            path.display()
        ),
        Some((path, SocketRejection::TooPermissive(mode))) => format!(
            "{} is mode {mode:o}, which other users could reach — refusing to use it.",
            path.display()
        ),
        Some((path, SocketRejection::ForeignOwner { owner, expected })) => format!(
            "{} is owned by uid {owner}, not {expected} — refusing to send credentials to it.",
            path.display()
        ),
    })
}

/// One HTTP/1.1 request over the Unix socket. Returns the status and body.
pub async fn socket_request(
    socket: &Path,
    method: &str,
    path: &str,
    token: &str,
    body: Option<&serde_json::Value>,
) -> Result<(u16, String, Vec<u8>), String> {
    socket_request_opt(socket, method, path, Some(token), body).await
}

/// The same request with an optional bearer token. `None` sends no
/// Authorization header at all — the member session's login door is
/// reached before any token exists, and the dashboard token must
/// never be presented as if it were a member credential.
pub async fn socket_request_opt(
    socket: &Path,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&serde_json::Value>,
) -> Result<(u16, String, Vec<u8>), String> {
    let payload = match body {
        Some(value) => Bytes::from(
            serde_json::to_vec(value)
                .map_err(|error| format!("Could not encode request body: {error}"))?,
        ),
        None => Bytes::new(),
    };
    let content_type = body.is_some().then_some("application/json");
    socket_request_raw(socket, method, path, token, payload, &[], content_type).await
}

/// One HTTP/1.1 request over the Unix socket with a raw byte body
/// and caller-named headers — the Stage 2 upload roads' shape: the
/// Library upload road's body IS the file, and the Play upload
/// road names its chunks in `x-upload-*` headers. The member token
/// rides the same Authorization header as every other session
/// request; the extra headers are validated by the caller in
/// `main.rs` before they ever reach here.
pub async fn socket_request_raw(
    socket: &Path,
    method: &str,
    path: &str,
    token: Option<&str>,
    payload: Bytes,
    headers: &[(String, String)],
    content_type: Option<&str>,
) -> Result<(u16, String, Vec<u8>), String> {
    let stream = UnixStream::connect(socket)
        .await
        .map_err(|error| format!("Could not reach the Macksie socket: {error}"))?;

    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|error| format!("Socket handshake failed: {error}"))?;

    tokio::spawn(async move {
        let _ = connection.await;
    });

    let mut builder = hyper::Request::builder()
        .method(method)
        .uri(path)
        // Core's local router requires a loopback Host header.
        .header(hyper::header::HOST, "127.0.0.1");
    if let Some(token) = token {
        builder = builder.header(hyper::header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(content_type) = content_type {
        builder = builder.header(hyper::header::CONTENT_TYPE, content_type);
    }
    for (name, value) in headers {
        builder = builder.header(name.as_str(), value.as_str());
    }

    let request = builder
        .body(Full::new(payload))
        .map_err(|error| format!("Could not build the Core request: {error}"))?;

    let response = sender
        .send_request(request)
        .await
        .map_err(|error| format!("Core request over the socket failed: {error}"))?;

    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(hyper::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    let bytes = response
        .into_body()
        .collect()
        .await
        .map_err(|error| format!("Could not read the Core response: {error}"))?
        .to_bytes();

    Ok((status, content_type, bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn temp_dir() -> PathBuf {
        let base = std::env::temp_dir().join(format!("macksie-transport-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&base);
        base
    }

    #[test]
    fn a_missing_socket_is_rejected() {
        let path = temp_dir().join("absent.sock");
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            inspect_socket(&path, 0),
            Err(SocketRejection::Missing),
            "a socket that does not exist must never be trusted"
        );
    }

    #[test]
    fn a_regular_file_masquerading_as_the_socket_is_rejected() {
        let path = temp_dir().join("not-a-socket.sock");
        std::fs::write(&path, b"impostor").expect("write decoy");

        let uid = current_uid().expect("uid");
        assert_eq!(inspect_socket(&path, uid), Err(SocketRejection::NotASocket));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_world_reachable_socket_is_rejected() {
        let path = temp_dir().join("loose.sock");
        let _ = std::fs::remove_file(&path);
        let _listener = UnixListener::bind(&path).expect("bind decoy socket");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666))
            .expect("loosen the mode");

        let uid = current_uid().expect("uid");
        assert!(
            matches!(
                inspect_socket(&path, uid),
                Err(SocketRejection::TooPermissive(_))
            ),
            "a socket others can reach must not receive the token"
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_socket_owned_by_someone_else_is_rejected() {
        let path = temp_dir().join("foreign.sock");
        let _ = std::fs::remove_file(&path);
        let _listener = UnixListener::bind(&path).expect("bind decoy socket");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("tighten the mode");

        let real_uid = current_uid().expect("uid");
        let pretend_uid = real_uid.wrapping_add(1);

        assert!(
            matches!(
                inspect_socket(&path, pretend_uid),
                Err(SocketRejection::ForeignOwner { .. })
            ),
            "a socket owned by another uid must not receive the token"
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_correct_socket_is_accepted_and_preferred_over_tcp() {
        let path = temp_dir().join("good.sock");
        let _ = std::fs::remove_file(&path);
        let _listener = UnixListener::bind(&path).expect("bind socket");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("tighten the mode");

        let uid = current_uid().expect("uid");
        assert_eq!(inspect_socket(&path, uid), Ok(()));

        let chosen =
            choose(std::slice::from_ref(&path), false, uid).expect("a valid socket must be chosen");
        assert_eq!(chosen, Transport::Socket(path.clone()));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_fake_tcp_listener_cannot_win_when_the_socket_is_absent() {
        // Stands in for the port-binding attack: something is listening on
        // TCP, but no trustworthy socket exists. The old code would have
        // connected and sent the token; discovery must refuse instead.
        let path = temp_dir().join("never-created.sock");
        let _ = std::fs::remove_file(&path);

        let uid = current_uid().expect("uid");
        let outcome = choose(&[path], false, uid);

        assert!(
            outcome.is_err(),
            "with no socket, the app must refuse rather than trust a TCP listener"
        );
    }

    #[test]
    fn tcp_is_reachable_only_when_explicitly_forced() {
        let uid = current_uid().expect("uid");
        assert_eq!(choose(&[], true, uid), Ok(Transport::Tcp));
    }
}
