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
    pub lan_url: Option<String>,
    handle: macksie_core::CoreHandle,
    _state_dir: Option<TempDir>,
    state_path: std::path::PathBuf,
}

impl TestCore {
    /// Boots a Core with fresh state. `lan_enabled` and `mesh_enabled` are
    /// off so no LAN listener, UDP mesh, or directory tasks are spawned.
    pub async fn spawn() -> Self {
        Self::spawn_configured(false, false).await
    }

    /// Boots a Core with a second loopback listener exercising the exact LAN
    /// route set without exposing the test outside this machine.
    pub async fn spawn_with_lan() -> Self {
        Self::spawn_configured(true, false).await
    }

    pub async fn spawn_with_tls_lan() -> Self {
        Self::spawn_configured(true, true).await
    }

    /// Boots a Core with the debug-only `--dev-dashboard` bootstrap enabled
    /// and returns the single-use launch token it minted. A release build has
    /// no code path that can mint one, so this returns the refusal instead —
    /// which is exactly what the release-mode test asserts.
    pub async fn try_spawn_dev_dashboard() -> Result<(Self, String), String> {
        let (core, launch) = Self::spawn_inner(false, false, true).await?;
        let launch = launch.ok_or("dev dashboard start minted no launch token")?;
        Ok((core, launch))
    }

    async fn spawn_configured(lan_enabled: bool, tls_enabled: bool) -> Self {
        Self::spawn_inner(lan_enabled, tls_enabled, false)
            .await
            .expect("start Core")
            .0
    }

    /// Boots a Core using an existing state directory path so the caller
    /// controls its lifetime — useful for restart-persistence tests
    /// where state must survive across Core instances. The caller is
    /// responsible for cleaning up the directory.
    pub async fn spawn_in_dir(state_path: std::path::PathBuf) -> Self {
        Self::spawn_inner_with_dir(false, false, false, state_path, None)
            .await
            .expect("start Core in existing dir")
            .0
    }

    async fn spawn_inner_with_dir(
        lan_enabled: bool,
        tls_enabled: bool,
        dev_dashboard: bool,
        state_path: std::path::PathBuf,
        temp_dir: Option<TempDir>,
    ) -> Result<(Self, Option<String>), String> {
        let port = free_port().await;
        let lan_port = free_port().await;

        let fixture_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut config = serde_json::json!({
            "listen_address": "127.0.0.1",
            "listen_port": port,
            "lan_enabled": lan_enabled,
            "lan_address": "127.0.0.1",
            "lan_port": lan_port,
            "mesh_enabled": false,
        });
        if tls_enabled {
            config["lan_tls_certificate_path"] = serde_json::Value::String(
                fixture_dir
                    .join("tls-test-cert.pem")
                    .to_string_lossy()
                    .into_owned(),
            );
            config["lan_tls_private_key_path"] = serde_json::Value::String(
                fixture_dir
                    .join("tls-test-key.pem")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        std::fs::write(state_path.join("core.json"), config.to_string())
            .expect("write test core.json");

        let base_dir = Some(state_path.clone());
        let handle = if dev_dashboard {
            macksie_core::start_with_dev_dashboard(base_dir, "linux-desktop").await?
        } else {
            macksie_core::start(base_dir, "linux-desktop").await?
        };
        let launch = handle.dev_launch_token().map(str::to_string);

        Ok((
            TestCore {
                url: format!("http://127.0.0.1:{port}"),
                lan_url: lan_enabled.then(|| {
                    let scheme = if tls_enabled { "https" } else { "http" };
                    format!("{scheme}://127.0.0.1:{lan_port}")
                }),
                handle,
                _state_dir: temp_dir,
                state_path,
            },
            launch,
        ))
    }

    async fn spawn_inner(
        lan_enabled: bool,
        tls_enabled: bool,
        dev_dashboard: bool,
    ) -> Result<(Self, Option<String>), String> {
        let port = free_port().await;
        let lan_port = free_port().await;
        let state_dir = TempDir::new().expect("temporary state directory");

        let fixture_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut config = serde_json::json!({
            "listen_address": "127.0.0.1",
            "listen_port": port,
            "lan_enabled": lan_enabled,
            "lan_address": "127.0.0.1",
            "lan_port": lan_port,
            "mesh_enabled": false,
        });
        if tls_enabled {
            config["lan_tls_certificate_path"] = serde_json::Value::String(
                fixture_dir
                    .join("tls-test-cert.pem")
                    .to_string_lossy()
                    .into_owned(),
            );
            config["lan_tls_private_key_path"] = serde_json::Value::String(
                fixture_dir
                    .join("tls-test-key.pem")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        std::fs::write(state_dir.path().join("core.json"), config.to_string())
            .expect("write test core.json");

        let state_path = state_dir.path().to_path_buf();
        let base_dir = Some(state_path.clone());
        let handle = if dev_dashboard {
            macksie_core::start_with_dev_dashboard(base_dir, "linux-desktop").await?
        } else {
            macksie_core::start(base_dir, "linux-desktop").await?
        };
        let launch = handle.dev_launch_token().map(str::to_string);

        Ok((
            TestCore {
                url: format!("http://127.0.0.1:{port}"),
                lan_url: lan_enabled.then(|| {
                    let scheme = if tls_enabled { "https" } else { "http" };
                    format!("{scheme}://127.0.0.1:{lan_port}")
                }),
                handle,
                _state_dir: Some(state_dir),
                state_path,
            },
            launch,
        ))
    }

    /// Stops the server and waits for its task to finish.
    pub async fn stop(self) {
        self.handle.stop().await.expect("Core stopped cleanly");
    }

    /// The local API bearer token this Core generated on first start. Every
    /// request to a protected local route must carry it as
    /// `Authorization: Bearer <token>` (see `core/src/auth.rs`).
    pub fn token(&self) -> String {
        std::fs::read_to_string(self.state_path.join("auth-token"))
            .expect("read the Core's auth token")
            .trim()
            .to_string()
    }

    /// The throwaway state directory this Core runs from.
    pub fn state_dir_path(&self) -> &std::path::Path {
        &self.state_path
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
