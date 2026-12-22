//! The Core's own state rests sealed (2026-12-20). A Core that starts in
//! a folder of plain state seals its `.json` files, each checked first;
//! the files read before the device key opens (or by other programs) stay
//! plain; members still sign in and use their rooms; after a restart it
//! all opens again; and nothing personal is readable on disk.

mod common;

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store
        .begin_activation(name, code, now)
        .expect("begin activation");
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    let session = store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
    session.access_token
}

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "POST" => client.post(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        _ => client.get(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn every_file(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(every_file(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[tokio::test]
async fn a_core_seals_its_plain_state_and_keeps_working() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    std::fs::write(
        dir.path().join("identity.json"),
        json!({ "identity": "statekeeper.macksie.local", "node_name": "lab-core", "display_name": "State Keeper" }).to_string(),
    )
    .expect("write identity");
    // Seeded before any Core opened the folder: plain on disk.
    let member = seed_member(dir.path(), "statekeeper.macksie.local", now);
    let accounts_before = std::fs::read(dir.path().join("accounts.json")).expect("accounts");
    assert!(
        !macksie_core::state_seal::is_sealed(&accounts_before),
        "seeded plain"
    );
    assert!(
        String::from_utf8_lossy(&accounts_before).contains("statekeeper.macksie.local@example.com")
    );

    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();

    // The member's session (kept in accounts.json, now sealed) still works.
    let (status, mine) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/ivy/mine",
        Some(&member),
        None,
    )
    .await;
    assert_eq!(status, 200, "a member still signs in: {mine}");

    let accounts = std::fs::read(dir.path().join("accounts.json")).expect("accounts");
    assert!(
        macksie_core::state_seal::is_sealed(&accounts),
        "accounts.json rests sealed"
    );
    for name in ["keys.json", "identity.json", "device.json", "core.json"] {
        if let Ok(bytes) = std::fs::read(dir.path().join(name)) {
            assert!(
                !macksie_core::state_seal::is_sealed(&bytes),
                "{name} stays plain"
            );
        }
    }
    // No `.json` state directly in the folder is plain, except the ones
    // that must be, and no file anywhere holds the member's email.
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_file()
            && name.ends_with(".json")
            && !macksie_core::state_seal::PLAIN_NAMES.contains(&name.as_str())
        {
            let bytes = std::fs::read(&path).unwrap();
            assert!(
                macksie_core::state_seal::is_sealed(&bytes) || bytes.is_empty(),
                "{name} is plain on disk"
            );
        }
    }
    for path in every_file(dir.path()) {
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(
            !bytes
                .windows(b"statekeeper.macksie.local@example.com".len())
                .any(|w| w == b"statekeeper.macksie.local@example.com"),
            "{} holds the member's email in the clear",
            path.display()
        );
    }

    // After a restart the same Core opens it all again.
    core.stop().await;
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let (status, mine) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/ivy/mine",
        Some(&member),
        None,
    )
    .await;
    assert_eq!(status, 200, "still signs in after a restart: {mine}");
    let opened =
        macksie_core::state_seal::read_to_string(dir.path().join("accounts.json")).expect("opens");
    assert!(
        opened.contains("statekeeper.macksie.local@example.com"),
        "the sealed accounts open to the same records"
    );
    core.stop().await;
}
