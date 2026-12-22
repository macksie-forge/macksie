//! COPIES over HTTP (backup-visibility brief, 2026-12-12): the
//! member's own count of how many times each library is backed up.
//! A real lab Core, a lab owner, plain folders in tempdirs standing
//! in for a backup drive. Proves the honesty rule: only copies that
//! verify as complete and recent are counted; behind, unreachable,
//! unchecked and stale copies are listed in plain words and are not.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

// ----- boot (the http_shops.rs pattern) -----

struct RunningCore {
    url: String,
    _handle: macksie_core::CoreHandle,
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

async fn spawn_core(dir: &Path, extra: Value) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    if let (Some(config), Some(extra)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            config.insert(key.clone(), value.clone());
        }
    }
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await {
            if response.status() == 200 {
                break;
            }
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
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

fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    activate(&store, name, &invite.code, now)
}

// ----- small wire helpers -----

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(path, bytes).expect("write fixture");
}

fn pictures<'a>(report: &'a Value) -> &'a Value {
    report["libraries"]
        .as_array()
        .expect("libraries")
        .iter()
        .find(|l| l["id"] == "pictures")
        .expect("pictures library")
}

#[tokio::test]
async fn copies_are_counted_honestly_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let pics: PathBuf = dir.path().join("pics");
    write(&pics.join("a.jpg"), b"aaaa");
    write(&pics.join("trip/b.jpg"), b"bbbbbb");
    write(&pics.join(".stfolder/marker"), b"x");
    let drive: PathBuf = dir.path().join("drive/pictures");
    write(&drive.join("a.jpg"), b"aaaa");
    write(&drive.join("trip/b.jpg"), b"bbbbbb");

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pics.to_string_lossy(), "backup_member_name": "knight" }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let (k, d) = (Some(knight.as_str()), Some(dame.as_str()));

    // Closed to the tokenless and to non-owners.
    assert_eq!(
        call(&client, base, "GET", "/api/v1/copies", None, None)
            .await
            .0,
        401
    );
    assert_eq!(
        call(&client, base, "GET", "/api/v1/copies", d, None)
            .await
            .0,
        403
    );
    assert_eq!(
        call(&client, base, "POST", "/api/v1/copies/verify", d, None)
            .await
            .0,
        403
    );

    // Only this computer so far: one copy, and it says so.
    let (status, report) = call(&client, base, "GET", "/api/v1/copies", k, None).await;
    assert_eq!(status, 200);
    let lib = pictures(&report);
    assert_eq!(lib["total"], 1);
    assert_eq!(lib["confirmed"], 1);
    assert_eq!(
        lib["copies"][0]["files"], 2,
        "hidden sync folders are not files"
    );

    // Name the drive: until checked it is listed but NOT counted.
    let (status, placed) = call(
        &client,
        base,
        "POST",
        "/api/v1/copies/places",
        k,
        Some(
            json!({"library": "pictures", "name": "backup drive", "kind": "backup_drive",
                    "path": drive.to_string_lossy()}),
        ),
    )
    .await;
    assert_eq!(status, 200, "{placed}");
    let id = placed["id"].as_str().expect("id").to_string();
    let (_, report) = call(&client, base, "GET", "/api/v1/copies", k, None).await;
    let lib = pictures(&report);
    assert_eq!(
        (lib["total"].as_u64(), lib["confirmed"].as_u64()),
        (Some(2), Some(1))
    );
    assert_eq!(lib["copies"][1]["state"], "unverified");
    assert_eq!(lib["copies"][1]["counted"], false);

    // Bad names are refused in plain words.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/copies/places",
        k,
        Some(json!({"library": "pictures", "name": "x", "kind": "backup_drive"})),
    )
    .await;
    assert_eq!(status, 400);

    // Verified complete: counted.
    let (_, report) = call(&client, base, "POST", "/api/v1/copies/verify", k, None).await;
    let lib = pictures(&report);
    assert_eq!(lib["confirmed"], 2);
    assert_eq!(lib["copies"][1]["state"], "current");

    // The drive falls behind (a file goes missing, another is a different size).
    std::fs::remove_file(drive.join("a.jpg")).expect("remove");
    write(&drive.join("trip/b.jpg"), b"b");
    let (_, report) = call(&client, base, "POST", "/api/v1/copies/verify", k, None).await;
    let lib = pictures(&report);
    assert_eq!(lib["confirmed"], 1);
    assert_eq!(lib["copies"][1]["state"], "behind");
    assert_eq!(lib["copies"][1]["files_found"], 0);
    assert_eq!(lib["copies"][1]["files_expected"], 2);

    // Unplugged: unreachable, not counted, not a green check.
    std::fs::remove_dir_all(dir.path().join("drive")).expect("unplug");
    let (_, report) = call(&client, base, "POST", "/api/v1/copies/verify", k, None).await;
    let lib = pictures(&report);
    assert_eq!(lib["copies"][1]["state"], "unreachable");
    assert_eq!(lib["confirmed"], 1);

    // Another computer reports in: needs adding first; reports count.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/copies/checkin",
        k,
        Some(json!({"library": "pictures", "name": "minidesk", "files": 2})),
    )
    .await;
    assert_eq!(status, 400);
    call(
        &client,
        base,
        "POST",
        "/api/v1/copies/places",
        k,
        Some(json!({"library": "pictures", "name": "minidesk", "kind": "computer"})),
    )
    .await;
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/copies/checkin",
        k,
        Some(json!({"library": "pictures", "name": "minidesk", "files": 1})),
    )
    .await;
    assert_eq!(status, 200);
    let (_, report) = call(&client, base, "GET", "/api/v1/copies", k, None).await;
    let mini = &pictures(&report)["copies"][2];
    assert_eq!(mini["state"], "behind");
    call(
        &client,
        base,
        "POST",
        "/api/v1/copies/checkin",
        k,
        Some(json!({"library": "pictures", "name": "minidesk", "files": 2})),
    )
    .await;
    let (_, report) = call(&client, base, "GET", "/api/v1/copies", k, None).await;
    let lib = pictures(&report);
    assert_eq!(lib["copies"][2]["state"], "current");
    assert_eq!(lib["copies"][2]["reported"], true);
    assert_eq!(lib["confirmed"], 2);

    // Forgetting a copy takes it out of the count.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/copies/places/remove",
        k,
        Some(json!({"id": id})),
    )
    .await;
    assert_eq!(status, 200);
    let (_, report) = call(&client, base, "GET", "/api/v1/copies", k, None).await;
    assert_eq!(pictures(&report)["total"], 2);

    // The Macksie data library is always present and has only this computer.
    let data = report["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == "data")
        .expect("data");
    assert_eq!(data["copies"][0]["where"], "This computer");
}
