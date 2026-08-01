//! Shared helpers for HTTP integration tests. Each test boots a real Core
//! through the public `macksie_core::start` entry point on an ephemeral
//! loopback port with its state in a temporary directory, so tests never
//! touch a developer's real `~/.config/macksie` state or the running
//! `macksie-core.service` on the host.
//!
//! Every integration test file compiles this module separately, so the
//! helpers look "unused" to the crates that don't call each one.
#![allow(dead_code)]
use tempfile::TempDir;

/// A running Core bound to an ephemeral loopback port with isolated state.
/// Dropping it without calling [`stop`](TestCore::stop) stops the server
/// when the test process exits; calling `stop` exercises the real clean
/// shutdown path.
pub struct TestCore {
    /// Base URL, e.g. `http://127.0.0.1:44567`.
    pub url: String,
    handle: macksie_core::CoreHandle,
    _state_dir: TempDir,
}

impl TestCore {
    /// Boots a Core with fresh state. `lan_enabled` and `mesh_enabled` are
    /// off so no LAN listener, UDP mesh, or directory tasks are spawned.
    pub async fn spawn() -> Self {
        let port = free_port().await;
        let state_dir = TempDir::new().expect("temporary state directory");

        std::fs::write(
            state_dir.path().join("core.json"),
            serde_json::json!({
                "listen_address": "127.0.0.1",
                "listen_port": port,
                "lan_enabled": false,
                "mesh_enabled": false,
            })
            .to_string(),
        )
        .expect("write test core.json");

        let handle = macksie_core::start(Some(state_dir.path().to_path_buf()), "linux-desktop")
            .await
            .expect("start Core");

        TestCore {
            url: format!("http://127.0.0.1:{port}"),
            handle,
            _state_dir: state_dir,
        }
    }

    /// Stops the server and waits for its task to finish.
    pub async fn stop(self) {
        self.handle.stop().await.expect("Core stopped cleanly");
    }

    /// The local API bearer token this Core generated on first start. Every
    /// request to a protected local route must carry it as
    /// `Authorization: Bearer <token>` (see `core/src/auth.rs`).
    pub fn token(&self) -> String {
        std::fs::read_to_string(self._state_dir.path().join("auth-token"))
            .expect("read the Core's auth token")
            .trim()
            .to_string()
    }

    /// The throwaway state directory this Core runs from.
    pub fn state_dir_path(&self) -> &std::path::Path {
        self._state_dir.path()
    }
}

/// Finds an OS-assigned free port by binding and releasing a listener.
async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind an ephemeral port");
    listener
        .local_addr()
        .expect("listener local address")
        .port()
}
