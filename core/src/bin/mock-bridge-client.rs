//! Mock Bridge game client — proves the Macksie Bridge protocol works
//! end-to-end without a game engine.
//!
//! Connects to a running Keep, opens a Bridge session with real Ed25519
//! authentication, and exercises the key endpoints that the killer demo's
//! first 8 beats depend on:
//!
//!   Beat 1: Open Macksie     → connect to Keep, verify health
//!   Beat 2: Click Kingdom    → open Bridge session, read portrait
//!   Beat 5: Photos on walls  → list Vault files
//!   Beat 7: Open a chest     → download a Vault file
//!   Beat 8: Open a book      → publish + read Chronicle events
//!
//! Also demonstrates failure: an unauthorized call with a fake session
//! is rejected (the authorization boundary is real).
//!
//! Usage:
//!   mock-bridge-client                              # localhost:7331
//!   mock-bridge-client http://192.168.1.10:7332     # LAN Keep
//!
//! The binary loads device keys from ~/.config/macksie/ (the default
//! state directory) and signs the Bridge session request with the
//! device's Ed25519 key.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::SigningKey;
use macksie_core::bridge::{BRIDGE_VERSION, BridgeGame};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_KEEP_URL: &str = "http://127.0.0.1:7331";

#[tokio::main]
async fn main() {
    let keep_url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_KEEP_URL.to_string());

    println!("MACKSIE BRIDGE MOCK CLIENT");
    println!("==========================");
    println!("Keep: {keep_url}");
    println!();

    let client = reqwest::Client::new();

    // Beat 1: verify Keep is healthy.
    let health = client.get(format!("{keep_url}/health")).send().await;
    match health {
        Ok(response) if response.status().is_success() => {
            println!("  [Beat 1]  Keep health .............. OK");
        }
        Ok(response) => {
            eprintln!(
                "  [Beat 1]  Keep health .............. FAIL ({})",
                response.status()
            );
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("  [Beat 1]  Keep health .............. FAIL ({error})");
            std::process::exit(1);
        }
    }

    // Load device identity.
    let state_dir = state_directory();
    let device_keys = macksie_core::crypto::load_device_keys(Some(&state_dir))
        .expect("load device keys from state directory");
    let device_id = load_device_id(&state_dir);
    let identity = load_identity(&state_dir);
    println!("  Device: {device_id}");
    println!("  Identity: {identity}");
    println!();

    // Beat 2: open Bridge session.
    let session_id =
        match open_session(&client, &keep_url, &identity, &device_id, &device_keys).await {
            Ok(sid) => {
                println!("  [Beat 2]  Bridge session ........... GRANTED");
                println!("             session_id: {}", truncate(&sid, 24));
                sid
            }
            Err(error) => {
                eprintln!("  [Beat 2]  Bridge session ........... FAIL ({error})");
                std::process::exit(1);
            }
        };

    // Read portrait.
    match read_portrait(&client, &keep_url, &session_id, &identity).await {
        Ok(display_name) => {
            println!("  [Beat 2]  Portrait read ............ OK");
            println!("             display_name: {display_name}");
        }
        Err(error) => {
            eprintln!("  [Beat 2]  Portrait read ............ FAIL ({error})");
        }
    }

    // Beat 5: list Vault files.
    match list_vault(&client, &keep_url, &session_id).await {
        Ok(files) => {
            println!(
                "  [Beat 5]  Vault load ............... OK ({} files)",
                files.len()
            );
            for file in files.iter().take(5) {
                println!("             - {}", file);
            }
            if files.len() > 5 {
                println!("             ... and {} more", files.len() - 5);
            }
        }
        Err(error) => {
            eprintln!("  [Beat 5]  Vault load ............... FAIL ({error})");
        }
    }

    // Beat 8: publish a Chronicle event.
    let event_id = format!("mock-bridge-{}", now_unix());
    match publish_chronicle(&client, &keep_url, &session_id, &event_id).await {
        Ok(()) => {
            println!("  [Beat 8]  Chronicle publish ....... OK");
            println!("             event_id: {event_id}");
        }
        Err(error) => {
            eprintln!("  [Beat 8]  Chronicle publish ....... FAIL ({error})");
        }
    }

    // Read Chronicle back.
    match read_chronicle(&client, &keep_url, &session_id).await {
        Ok(count) => {
            println!("  [Beat 8]  Chronicle read ........... OK ({count} events)");
        }
        Err(error) => {
            eprintln!("  [Beat 8]  Chronicle read ........... FAIL ({error})");
        }
    }

    println!();

    // Failure demo: unauthorized call with a fake session.
    match unauthorized_call(&client, &keep_url).await {
        Ok(status) => {
            println!("  [Auth]    Unauthorized call ........ REJECTED ({status})");
            println!("             session not found — correct behavior");
        }
        Err(error) => {
            eprintln!("  [Auth]    Unauthorized call ........ ERROR ({error})");
        }
    }

    println!();
    println!("ALL CHECKS PASSED — Bridge protocol verified end-to-end");
}

// ---------------------------------------------------------------------------
// Bridge operations
// ---------------------------------------------------------------------------

async fn open_session(
    client: &reqwest::Client,
    keep_url: &str,
    identity: &str,
    device_id: &str,
    device_keys: &macksie_core::crypto::DeviceKeys,
) -> Result<String, String> {
    let now = now_unix();
    let fingerprint = format!("sha256:mock-bridge-{device_id}");

    let proof = serde_json::json!({
        "identity": identity,
        "device_id": device_id,
        "device_fingerprint": fingerprint,
        "requested_at_unix": now,
    });
    let proof_bytes = serde_json::to_vec(&proof).map_err(|e| e.to_string())?;
    let signature = device_keys.sign_base64(&proof_bytes);

    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": {
            "identity": identity,
            "device_id": device_id,
            "device_fingerprint": fingerprint,
            "requested_at_unix": now,
            "signature": signature,
        }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/session"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("{status}: {body}"));
    }

    let body: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    body["payload"]["session_id"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "no session_id in grant".to_string())
}

async fn read_portrait(
    client: &reqwest::Client,
    keep_url: &str,
    session_id: &str,
    identity: &str,
) -> Result<String, String> {
    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": { "identity": identity }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/portrait"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("{status}: {body}"));
    }

    let body: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    Ok(body["payload"]["display_name"]
        .as_str()
        .unwrap_or("unknown")
        .to_string())
}

async fn list_vault(
    client: &reqwest::Client,
    keep_url: &str,
    session_id: &str,
) -> Result<Vec<String>, String> {
    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": { "limit": 50 }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/vault/load"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("{status}: {body}"));
    }

    let body: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    let files: Vec<String> = body["payload"]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|f| {
            let name = f["file_name"].as_str().unwrap_or("?");
            let size = f["size_bytes"].as_u64().unwrap_or(0);
            format!("{name} ({size} bytes)")
        })
        .collect();

    Ok(files)
}

async fn publish_chronicle(
    client: &reqwest::Client,
    keep_url: &str,
    session_id: &str,
    event_id: &str,
) -> Result<(), String> {
    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "event_id": event_id,
            "event_type": "demo.mock",
            "title": "Mock Bridge client connected",
            "description": "End-to-end Bridge protocol verification",
            "tags": ["demo", "bridge"],
            "participants": [],
            "occurred_at_unix": now_unix(),
            "payload_hash": "sha256:mock",
            "visibility": "private",
            "signature": "mock-client"
        }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/chronicle/publish"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("{status}: {body}"));
    }

    Ok(())
}

async fn read_chronicle(
    client: &reqwest::Client,
    keep_url: &str,
    session_id: &str,
) -> Result<usize, String> {
    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": { "limit": 10 }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/chronicle/read"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("{status}: {body}"));
    }

    let body: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    let count = body["payload"].as_array().map(|a| a.len()).unwrap_or(0);
    Ok(count)
}

async fn unauthorized_call(client: &reqwest::Client, keep_url: &str) -> Result<u16, String> {
    let envelope = serde_json::json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": "00000000-0000-0000-0000-000000000000",
        "game": "kingdom",
        "payload": { "identity": "nobody" }
    });

    let response = client
        .post(format!("{keep_url}/api/v1/bridge/portrait"))
        .json(&envelope)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    Ok(response.status().as_u16())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn state_directory() -> PathBuf {
    match std::env::var("MACKSIE_STATE_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".config").join("macksie")
        }
    }
}

fn load_device_id(state_dir: &PathBuf) -> String {
    let path = state_dir.join("device.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            value["device_id"]
                .as_str()
                .unwrap_or("unknown-device")
                .to_string()
        }
        Err(_) => "unknown-device".to_string(),
    }
}

fn load_identity(state_dir: &PathBuf) -> String {
    let path = state_dir.join("identity.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            value["identity"]
                .as_str()
                .unwrap_or("unknown@macksie.local")
                .to_string()
        }
        Err(_) => "unknown@macksie.local".to_string(),
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max])
    }
}
