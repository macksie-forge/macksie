//! Integration test: demo identity fixtures.
//!
//! Spawns two Keeps (Maxwell and Scarlett) with LAN + mesh + Directory
//! so they discover each other and can deliver Kin events, establishes
//! a Kin relationship, uploads sample photos to Maxwell's Vault, opens
//! Bridge sessions on both, and verifies the full lifecycle — the
//! repeatable demo environment that setup-demo.sh creates through the
//! shell.
//!
//! This file carries its own spawn helpers (`DemoCore`, `DemoDirectory`)
//! rather than using `common::TestCore` because the demo requires LAN +
//! mesh + Directory for cross-node Kin delivery.

mod common;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use macksie_core::bridge::BRIDGE_VERSION;
use serde_json::{Value, json};
use std::process::{Child, Command};

/// A small fake photograph — not a real PNG but the Vault does not
/// validate image format.
// Run #9: the Vault sniffs claimed types — the fixture is a
// whole minimal PNG now (signature, IHDR, IEND), not just a
// signature with words after it.
const FAKE_PHOTO_A: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00IEND\xaeB\x60\x82";
const FAKE_PHOTO_B: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x02\x00\x00\x00\x01\x08\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00IEND\xaeB\x60\x82";

// ── DemoDirectory: a local Directory process ───────────────────────

struct DemoDirectory {
    url: String,
    process: Child,
    _home_dir: tempfile::TempDir,
}

impl DemoDirectory {
    async fn spawn() -> Self {
        let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let directory_bin = repo_root.join("directory/target/release/macksie-directory");
        if !directory_bin.exists() {
            // The Directory is its own workspace and a fresh clone (or CI
            // runner) has no prebuilt binary, so build it on first use.
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
            let status = Command::new(cargo)
                .args(["build", "--release", "--manifest-path"])
                .arg(repo_root.join("directory/Cargo.toml"))
                .status()
                .expect("run cargo to build the Directory");
            assert!(status.success(), "building the Directory crate failed");
            assert!(
                directory_bin.exists(),
                "macksie-directory binary not found at {} after building the directory/ crate",
                directory_bin.display()
            );
        }

        let home_dir = tempfile::TempDir::new().expect("temp dir for directory");
        let port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
            listener.local_addr().unwrap().port()
        };

        let process = Command::new(&directory_bin)
            .env("HOME", home_dir.path())
            .env("DIRECTORY_LISTEN_ADDRESS", "127.0.0.1")
            .env("DIRECTORY_LISTEN_PORT", port.to_string())
            .env("DIRECTORY_ALLOW_TOFU", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn macksie-directory");

        let url = format!("http://127.0.0.1:{port}");

        // Wait for the Directory to become healthy
        let client = reqwest::Client::new();
        for _ in 0..50 {
            if let Ok(r) = client.get(format!("{url}/health")).send().await
                && r.status().is_success()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }

        DemoDirectory {
            url,
            process,
            _home_dir: home_dir,
        }
    }
}

impl Drop for DemoDirectory {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

// ── DemoCore: a Keep with LAN + mesh + Directory ──────────────────

struct DemoCore {
    url: String,
    handle: macksie_core::CoreHandle,
    state_path: std::path::PathBuf,
    _state_dir: tempfile::TempDir,
}

impl DemoCore {
    async fn spawn_with_mesh(
        identity: &str,
        display_name: &str,
        mesh_announce_port: u16,
        directory_url: &str,
    ) -> Self {
        let state_dir = tempfile::TempDir::new().expect("temp dir for demo core");
        let state_path = state_dir.path().to_path_buf();

        // Write identity.json
        let id_json = json!({
            "identity": identity,
            "node_name": display_name,
            "display_name": display_name,
        });
        std::fs::write(state_path.join("identity.json"), id_json.to_string())
            .expect("write identity.json");

        // Write sanctuary.json with Open discovery so mesh announcements
        // are not suppressed (the default is Invisible).
        let sanctuary_json = json!({
            "policies": [{
                "identity": identity,
                "public_discovery": "open",
                "contact_policy": { "allow_list": [] },
                "voice_policy": "disabled",
                "stream_policy": "disabled",
                "updated_at_unix": 0,
            }],
        });
        std::fs::write(
            state_path.join("sanctuary.json"),
            sanctuary_json.to_string(),
        )
        .expect("write sanctuary.json");

        // Generate self-signed TLS certs for the LAN listener
        let tls_dir = state_path.join("tls");
        std::fs::create_dir_all(&tls_dir).expect("create tls dir");
        let cert_path = tls_dir.join("cert.pem");
        let key_path = tls_dir.join("key.pem");
        let status = Command::new("openssl")
            .args([
                "req",
                "-x509",
                "-newkey",
                "ed25519",
                "-nodes",
                "-days",
                "2",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=DNS:localhost,IP:127.0.0.1",
                "-keyout",
                &key_path.to_string_lossy(),
                "-out",
                &cert_path.to_string_lossy(),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("run openssl");
        assert!(status.success(), "openssl cert generation failed");

        let port = free_port().await;
        let lan_port = free_port().await;
        let relay_port = free_port().await;

        let config = json!({
            "listen_address": "127.0.0.1",
            "listen_port": port,
            "lan_enabled": true,
            "lan_address": "127.0.0.1",
            "lan_port": lan_port,
            "lan_tls_certificate_path": "tls/cert.pem",
            "lan_tls_private_key_path": "tls/key.pem",
            "mesh_enabled": true,
            "mesh_relay_port": relay_port,
            "mesh_announce_address": "127.255.255.255",
            "mesh_announce_port": mesh_announce_port,
            "directory_url": directory_url,
            "public_address": format!("https://127.0.0.1:{}", lan_port),
        });
        std::fs::write(state_path.join("core.json"), config.to_string()).expect("write core.json");

        let handle = macksie_core::start(Some(state_path.clone()), "linux-desktop")
            .await
            .expect("start demo Core");

        DemoCore {
            url: format!("http://127.0.0.1:{port}"),
            handle,
            state_path,
            _state_dir: state_dir,
        }
    }

    fn token(&self) -> String {
        std::fs::read_to_string(self.state_path.join("auth-token"))
            .expect("read auth-token")
            .trim()
            .to_string()
    }

    async fn stop(self) {
        self.handle.stop().await.expect("Core stopped cleanly");
    }
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    listener.local_addr().expect("local addr").port()
}

// ── API helpers ──────────────────────────────────────────────────────

async fn get_identity(core: &DemoCore) -> String {
    let client = reqwest::Client::new();
    let response = client
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity");
    let body: Value = response.json().await.expect("identity JSON");
    body["identity"].as_str().unwrap().to_string()
}

async fn get_device_id(core: &DemoCore) -> String {
    let client = reqwest::Client::new();
    let response = client
        .get(format!("{}/api/v1/device", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/device");
    let body: Value = response.json().await.expect("device JSON");
    body["device_id"].as_str().unwrap().to_string()
}

async fn wait_for_health(core: &DemoCore) {
    let client = reqwest::Client::new();
    for _ in 0..50 {
        if let Ok(r) = client
            .get(format!("{}/api/v1/health", core.url))
            .send()
            .await
            && r.status().is_success()
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    panic!("Core at {} never became healthy", core.url);
}

/// Establish a real Bridge session, signing the proof with the device's
/// Ed25519 key.
async fn establish_real_session(core: &DemoCore) -> String {
    let client = reqwest::Client::new();
    let identity = get_identity(core).await;
    let device_id = get_device_id(core).await;
    let state_dir = core.state_path.clone();
    let device_keys =
        macksie_core::crypto::load_device_keys(Some(&state_dir)).expect("load device keys");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let fingerprint = format!("sha256:test-{device_id}");

    let proof = json!({
        "identity": identity,
        "device_id": device_id,
        "device_fingerprint": fingerprint,
        "requested_at_unix": now,
    });
    let sig = device_keys.sign_base64(&serde_json::to_vec(&proof).unwrap());

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": {
            "identity": identity,
            "device_id": device_id,
            "device_fingerprint": fingerprint,
            "requested_at_unix": now,
            "signature": sig,
        }
    });

    let response = client
        .post(format!("{}/api/v1/bridge/session", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST /api/v1/bridge/session");
    assert_eq!(
        response.status(),
        reqwest::StatusCode::OK,
        "bridge session request must succeed"
    );
    let body: Value = response.json().await.expect("grant JSON");
    body["payload"]["session_id"]
        .as_str()
        .expect("session_id")
        .to_string()
}

async fn read_portrait(core: &DemoCore, session_id: &str) -> Value {
    let client = reqwest::Client::new();
    let identity = get_identity(core).await;

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "identity": identity,
        }
    });

    let response = client
        .post(format!("{}/api/v1/bridge/portrait", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST /api/v1/bridge/portrait");
    assert_eq!(
        response.status(),
        reqwest::StatusCode::OK,
        "portrait read must succeed"
    );
    response.json().await.expect("portrait JSON")
}

// ── tests ────────────────────────────────────────────────────────────

/// Full demo fixture lifecycle: Directory, two Keeps, Kin relationship,
/// Vault photos, Bridge sessions, portrait reads.
#[tokio::test]
async fn demo_two_node_fixture() {
    let client = reqwest::Client::new();

    // Start a local Directory for cross-node key resolution
    let directory = DemoDirectory::spawn().await;

    // Shared mesh announce port so both Keeps discover each other
    let mesh_port = free_port().await;

    // ── spawn two Keeps with distinct identities ─────────────────
    let maxwell = DemoCore::spawn_with_mesh(
        "demo-maxwell.macksie.com",
        "Maxwell",
        mesh_port,
        &directory.url,
    )
    .await;
    let scarlett = DemoCore::spawn_with_mesh(
        "demo-scarlett.macksie.com",
        "Scarlett",
        mesh_port,
        &directory.url,
    )
    .await;

    wait_for_health(&maxwell).await;
    wait_for_health(&scarlett).await;

    let maxwell_identity = get_identity(&maxwell).await;
    let scarlett_identity = get_identity(&scarlett).await;

    assert_eq!(maxwell_identity, "demo-maxwell.macksie.com");
    assert_eq!(scarlett_identity, "demo-scarlett.macksie.com");

    // Wait for both Keeps to register with the Directory
    for _ in 0..40 {
        let m_ok = client
            .get(format!(
                "{}/api/v1/directory/{}",
                directory.url, maxwell_identity
            ))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);

        let s_ok = client
            .get(format!(
                "{}/api/v1/directory/{}",
                directory.url, scarlett_identity
            ))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);

        if m_ok && s_ok {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    // Wait for mesh discovery
    for _ in 0..40 {
        let m_peers: Vec<Value> = client
            .get(format!("{}/api/v1/mesh/peers", maxwell.url))
            .bearer_auth(maxwell.token())
            .send()
            .await
            .expect("GET maxwell mesh peers")
            .json()
            .await
            .unwrap_or_default();

        let s_peers: Vec<Value> = client
            .get(format!("{}/api/v1/mesh/peers", scarlett.url))
            .bearer_auth(scarlett.token())
            .send()
            .await
            .expect("GET scarlett mesh peers")
            .json()
            .await
            .unwrap_or_default();

        if !m_peers.is_empty() && !s_peers.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }

    // ── Kin relationship: Maxwell proposes, Scarlett accepts ─────
    let propose_body = json!({
        "recipient_identity": scarlett_identity,
        "proposer_label": "kin",
    });
    let propose_response = client
        .post(format!("{}/api/v1/kin/relationships", maxwell.url))
        .bearer_auth(maxwell.token())
        .json(&propose_body)
        .send()
        .await
        .expect("POST /api/v1/kin/relationships");
    assert_eq!(
        propose_response.status(),
        reqwest::StatusCode::OK,
        "Kin proposal must succeed"
    );
    let propose_json: Value = propose_response.json().await.expect("proposal JSON");
    let rel_id = propose_json["proposal"]["relationship_id"]
        .as_str()
        .expect("relationship_id")
        .to_string();
    assert!(!rel_id.is_empty(), "relationship_id must not be empty");

    // Wait for the proposal to arrive at Scarlett's Keep
    let mut delivered = false;
    for _ in 0..30 {
        let list = client
            .get(format!("{}/api/v1/kin/relationships", scarlett.url))
            .bearer_auth(scarlett.token())
            .send()
            .await
            .expect("GET scarlett relationships");
        let rels: Vec<Value> = list.json().await.expect("relationships JSON");
        if !rels.is_empty() {
            delivered = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    assert!(
        delivered,
        "Kin proposal must be delivered to Scarlett's Keep"
    );

    // Scarlett accepts
    let accept_body = json!({
        "relationship_id": rel_id,
        "responder_label": "scarlett",
        "accepted": true,
    });
    let accept_response = client
        .post(format!("{}/api/v1/kin/relationships/respond", scarlett.url))
        .bearer_auth(scarlett.token())
        .json(&accept_body)
        .send()
        .await
        .expect("POST /api/v1/kin/relationships/respond");
    assert_eq!(
        accept_response.status(),
        reqwest::StatusCode::OK,
        "Kin accept must succeed"
    );
    let accept_json: Value = accept_response.json().await.expect("accept JSON");
    assert_eq!(
        accept_json["response"]["decision"].as_str(),
        Some("Accepted"),
        "decision must be Accepted"
    );

    // Wait for both to converge on Active
    let mut converged = false;
    for _ in 0..40 {
        let m_list: Vec<Value> = client
            .get(format!("{}/api/v1/kin/relationships", maxwell.url))
            .bearer_auth(maxwell.token())
            .send()
            .await
            .expect("GET maxwell relationships")
            .json()
            .await
            .expect("rels JSON");

        let s_list: Vec<Value> = client
            .get(format!("{}/api/v1/kin/relationships", scarlett.url))
            .bearer_auth(scarlett.token())
            .send()
            .await
            .expect("GET scarlett relationships")
            .json()
            .await
            .expect("rels JSON");

        let m_state = m_list
            .first()
            .and_then(|r| r["state"].as_str())
            .unwrap_or("none");
        let s_state = s_list
            .first()
            .and_then(|r| r["state"].as_str())
            .unwrap_or("none");

        if m_state == "Active" && s_state == "Active" {
            converged = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    assert!(
        converged,
        "both Keeps must converge on Active relationship state"
    );

    // ── upload sample photos to Maxwell's Vault ──────────────────
    let upload_body_a = json!({
        "file_name": "demo-sunset.png",
        "content_type": "image/png",
        "visibility": "private",
        "content_base64": STANDARD.encode(FAKE_PHOTO_A),
    });
    let upload_a = client
        .post(format!("{}/api/v1/files", maxwell.url))
        .bearer_auth(maxwell.token())
        .json(&upload_body_a)
        .send()
        .await
        .expect("POST /api/v1/files (sunset)");
    assert_eq!(
        upload_a.status(),
        reqwest::StatusCode::OK,
        "first Vault upload must succeed"
    );
    let stored_a: Value = upload_a.json().await.expect("stored file JSON");
    assert_eq!(stored_a["file_name"], "demo-sunset.png");

    let upload_body_b = json!({
        "file_name": "demo-portrait.png",
        "content_type": "image/png",
        "visibility": "private",
        "content_base64": STANDARD.encode(FAKE_PHOTO_B),
    });
    let upload_b = client
        .post(format!("{}/api/v1/files", maxwell.url))
        .bearer_auth(maxwell.token())
        .json(&upload_body_b)
        .send()
        .await
        .expect("POST /api/v1/files (portrait)");
    assert_eq!(
        upload_b.status(),
        reqwest::StatusCode::OK,
        "second Vault upload must succeed"
    );
    let stored_b: Value = upload_b.json().await.expect("stored file JSON");
    assert_eq!(stored_b["file_name"], "demo-portrait.png");

    // Verify both photos appear in Maxwell's Vault listing
    let list_response = client
        .get(format!("{}/api/v1/files", maxwell.url))
        .bearer_auth(maxwell.token())
        .send()
        .await
        .expect("GET /api/v1/files");
    let vault_listing: Vec<Value> = list_response.json().await.expect("Vault list JSON");
    let file_names: Vec<&str> = vault_listing
        .iter()
        .filter_map(|f| f["file_name"].as_str())
        .collect();
    assert!(
        file_names.contains(&"demo-sunset.png"),
        "Vault listing must contain demo-sunset.png"
    );
    assert!(
        file_names.contains(&"demo-portrait.png"),
        "Vault listing must contain demo-portrait.png"
    );

    // ── open Bridge sessions on both Keeps ───────────────────────
    let maxwell_session = establish_real_session(&maxwell).await;
    assert!(
        !maxwell_session.is_empty(),
        "Maxwell's Bridge session must have a session_id"
    );

    let scarlett_session = establish_real_session(&scarlett).await;
    assert!(
        !scarlett_session.is_empty(),
        "Scarlett's Bridge session must have a session_id"
    );

    // ── read portraits through Bridge ────────────────────────────
    let maxwell_portrait = read_portrait(&maxwell, &maxwell_session).await;
    assert_eq!(maxwell_portrait["type"], "bridge/portrait/record");
    assert_eq!(maxwell_portrait["payload"]["identity"], maxwell_identity);

    let scarlett_portrait = read_portrait(&scarlett, &scarlett_session).await;
    assert_eq!(scarlett_portrait["type"], "bridge/portrait/record");
    assert_eq!(scarlett_portrait["payload"]["identity"], scarlett_identity);

    // Both portraits must carry a Keep signature
    assert!(
        !maxwell_portrait["payload"]["keep_signature"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        "Maxwell's portrait must carry a Keep signature"
    );
    assert!(
        !scarlett_portrait["payload"]["keep_signature"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        "Scarlett's portrait must carry a Keep signature"
    );

    // Clean shutdown
    maxwell.stop().await;
    scarlett.stop().await;
    // directory is dropped here (kills the process)
}

/// Verify that a Kin grant requires an Active relationship — stranger
/// grants are rejected with 409 Conflict. Uses isolated Keeps without
/// mesh because the grant is rejected locally before delivery.
#[tokio::test]
async fn demo_grant_requires_active_relationship() {
    let client = reqwest::Client::new();

    let maxwell_dir = tempfile::TempDir::new().expect("temp dir");
    let stranger_dir = tempfile::TempDir::new().expect("temp dir");

    let maxwell_id = json!({
        "identity": "demo-maxwell.macksie.com",
        "node_name": "Maxwell",
        "display_name": "Maxwell",
    });
    let stranger_id = json!({
        "identity": "demo-stranger.macksie.com",
        "node_name": "Stranger",
        "display_name": "Stranger",
    });
    std::fs::write(
        maxwell_dir.path().join("identity.json"),
        maxwell_id.to_string(),
    )
    .unwrap();
    std::fs::write(
        stranger_dir.path().join("identity.json"),
        stranger_id.to_string(),
    )
    .unwrap();

    let maxwell = common::TestCore::spawn_in_dir(maxwell_dir.path().to_path_buf()).await;
    let stranger = common::TestCore::spawn_in_dir(stranger_dir.path().to_path_buf()).await;

    // Get the stranger's identity
    let stranger_identity = {
        let response = client
            .get(format!("{}/api/v1/identity", stranger.url))
            .bearer_auth(stranger.token())
            .send()
            .await
            .expect("GET /api/v1/identity");
        let body: Value = response.json().await.expect("identity JSON");
        body["identity"].as_str().unwrap().to_string()
    };

    // Issue a grant to a stranger (no relationship) — must fail 409
    let grant_body = json!({
        "audience_identity": stranger_identity,
        "capability": "PicAlbumRead",
        "resource_id": "pic.album/family",
        "constraints": {},
    });
    let grant_response = client
        .post(format!("{}/api/v1/kin/grants", maxwell.url))
        .bearer_auth(maxwell.token())
        .json(&grant_body)
        .send()
        .await
        .expect("POST /api/v1/kin/grants to stranger");
    assert_eq!(
        grant_response.status(),
        reqwest::StatusCode::CONFLICT,
        "grant to unrelated identity must be rejected with 409"
    );

    maxwell.stop().await;
    stranger.stop().await;
}
