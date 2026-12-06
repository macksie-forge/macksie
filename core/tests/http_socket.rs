//! The Unix-domain socket half of the local API.
//!
//! These tests speak HTTP/1.1 over the socket by hand rather than pulling in
//! a UDS-capable client: `reqwest` cannot dial a Unix socket, and a raw
//! request is short enough that hand-writing it is clearer than adding a
//! hyper client stack to the dev-dependencies.

#![cfg(target_os = "linux")]

mod common;

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

/// Sends one request over the socket and returns the raw response.
async fn socket_request(path: &std::path::Path, request: &str) -> String {
    let mut stream = UnixStream::connect(path)
        .await
        .expect("connect to the Macksie socket");
    stream
        .write_all(request.as_bytes())
        .await
        .expect("write request");
    stream.flush().await.expect("flush request");

    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .expect("read response");
    String::from_utf8_lossy(&response).into_owned()
}

fn get(path: &str, token: Option<&str>) -> String {
    let authorization = match token {
        Some(token) => format!("Authorization: Bearer {token}\r\n"),
        None => String::new(),
    };
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{authorization}Connection: close\r\n\r\n")
}

#[tokio::test]
async fn the_socket_is_created_at_0600_beside_the_token_file() {
    let core = common::TestCore::spawn().await;
    let socket = core.state_dir_path().join("macksie-core.sock");

    let metadata = std::fs::metadata(&socket).expect("the socket must exist");
    assert_eq!(
        metadata.permissions().mode() & 0o777,
        0o600,
        "the socket must not be reachable by group or other"
    );
    assert_eq!(
        metadata.uid(),
        std::fs::metadata(core.state_dir_path().join("auth-token"))
            .expect("stat the token file")
            .uid(),
        "the socket and the token file must share an owner"
    );

    core.stop().await;
}

#[tokio::test]
async fn the_socket_serves_the_local_api_to_an_authenticated_owner() {
    let core = common::TestCore::spawn().await;
    let socket = core.state_dir_path().join("macksie-core.sock");

    let response = socket_request(&socket, &get("/api/v1/identity", Some(&core.token()))).await;

    assert!(
        response.starts_with("HTTP/1.1 200"),
        "expected 200 over the socket, got: {}",
        response.lines().next().unwrap_or_default()
    );

    core.stop().await;
}

/// The socket narrows who may knock; it does not replace the bearer token.
/// A same-uid process still has to present it.
#[tokio::test]
async fn the_socket_still_requires_the_bearer_token() {
    let core = common::TestCore::spawn().await;
    let socket = core.state_dir_path().join("macksie-core.sock");

    let response = socket_request(&socket, &get("/api/v1/identity", None)).await;

    assert!(
        response.starts_with("HTTP/1.1 401"),
        "expected 401 over the socket, got: {}",
        response.lines().next().unwrap_or_default()
    );

    core.stop().await;
}

/// A wrong token is refused over the socket exactly as it is over TCP.
#[tokio::test]
async fn the_socket_refuses_a_wrong_bearer_token() {
    let core = common::TestCore::spawn().await;
    let socket = core.state_dir_path().join("macksie-core.sock");

    let response = socket_request(&socket, &get("/api/v1/identity", Some("not-the-token"))).await;

    assert!(
        response.starts_with("HTTP/1.1 401"),
        "expected 401 over the socket, got: {}",
        response.lines().next().unwrap_or_default()
    );

    core.stop().await;
}

/// The peer-uid gate itself cannot be exercised from an ordinary test run:
/// connecting as a *different* uid needs a second account and privileges the
/// test process does not have, and the 0600 mode means the kernel refuses
/// the connection before the gate is ever consulted.
///
/// What is testable is that the gate is wired in and fails closed for the
/// owner's own connections — covered by the three tests above, all of which
/// pass through `require_owner_uid` before reaching a route. The mode and
/// ownership that make a foreign uid impossible are asserted in
/// `the_socket_is_created_at_0600_beside_the_token_file` and in the unit
/// tests in `core/src/socket.rs`.
#[tokio::test]
async fn a_foreign_uid_cannot_reach_the_socket_by_construction() {
    let core = common::TestCore::spawn().await;
    let socket = core.state_dir_path().join("macksie-core.sock");

    let metadata = std::fs::metadata(&socket).expect("stat the socket");
    let mode = metadata.permissions().mode() & 0o777;

    assert_eq!(
        mode & 0o077,
        0,
        "group and other must have no access at all"
    );

    core.stop().await;
}
