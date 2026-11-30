//! TEDDY QUEST over HTTP (TEDDY-QUEST.md §8, slice 1):
//! Scarlett's shelf on the wire — cataloging a photo that
//! stands on the pictures shelf, the family circle reading
//! each other's shelves, a stranger seeing nothing and
//! touching nothing (the one no-oracle sentence at 404), the
//! portrait queue reading back queued, and the drop emptying
//! the shelf while the photo itself stays in the Library.
//! Lab accounts only; temp state only; the pictures are
//! fixture files in a temp pictures dir, indexed by the real
//! Library at Core start.

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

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
    if let (Some(target), Some(source)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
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
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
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
    let invite = store.issue_invite(inviter, name, now).expect("issue invite");
    activate(&store, name, &invite.code, now)
}

/// A child brought in by a parent is born linked — the parent
/// and the child stand in each other's family circle.
fn seed_child(dir: &Path, parent: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let brought = store
        .bring_in_child(parent, name, 2019, true, now)
        .expect("bring in child");
    activate(&store, name, &brought.code, now)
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

const NO_SUCH: &str = "No such thing stands in your collection.";
const NO_PHOTO: &str = "That photo does not stand on the pictures shelf.";

#[tokio::test]
async fn teddy_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let kiddo = seed_child(dir.path(), "knight", "kiddo", now);
    let stranger = seed_invitee(dir.path(), "knight", "stranger", now);

    // The Library's pictures shelf: two photographs and one
    // file that is not a picture at all.
    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    std::fs::write(pictures.join("teddy.jpg"), b"a photographed bear").expect("photo");
    std::fs::write(pictures.join("kid.jpg"), b"a photographed fox").expect("photo");
    std::fs::write(pictures.join("notes.txt"), b"not a picture").expect("not a photo");

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pictures.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no shelf: all five roads refuse the
    // anonymous.
    for (method, path, body) in [
        ("GET", "/api/v1/teddy", None),
        (
            "POST",
            "/api/v1/teddy/catalog",
            Some(json!({ "photo_path": "teddy.jpg", "name": "X", "story": "s" })),
        ),
        (
            "POST",
            "/api/v1/teddy/edit",
            Some(json!({ "id": "x", "name": "X", "story": "s" })),
        ),
        ("POST", "/api/v1/teddy/portrait", Some(json!({ "id": "x" }))),
        ("POST", "/api/v1/teddy/drop", Some(json!({ "id": "x" }))),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }

    // Catalog the bear: it stands, named, with its story and
    // no portrait asked for yet.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({
            "photo_path": "teddy.jpg",
            "name": "Sir Buttons",
            "story": "A bear of great dignity.",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let specimen = &answer["specimen"];
    assert_eq!(specimen["owner"], "knight");
    assert_eq!(specimen["name"], "Sir Buttons");
    assert_eq!(specimen["story"], "A bear of great dignity.");
    assert_eq!(specimen["photo_path"], "teddy.jpg");
    assert_eq!(specimen["portrait"]["state"], "none");
    assert_eq!(specimen["portrait"]["queued_at"], Value::Null);
    let id = specimen["id"].as_str().expect("specimen id").to_string();

    // The same photo again: refused, naming the standing bear.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({ "photo_path": "teddy.jpg", "name": "Other", "story": "s" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "That photo already stands in your collection as Sir Buttons."
    );

    // A file that is not a picture, and a path that stands
    // nowhere: the one photo sentence for both.
    for photo_path in ["notes.txt", "missing.jpg"] {
        let (status, refusal) = call(
            &client,
            base,
            "POST",
            "/api/v1/teddy/catalog",
            Some(&knight),
            Some(json!({ "photo_path": photo_path, "name": "X", "story": "s" })),
        )
        .await;
        assert_eq!(status, 400, "{photo_path}: {refusal}");
        assert_eq!(refusal["error"], NO_PHOTO);
    }

    // The shelf reads back: the owner sees the bear, the
    // linked child sees it too (the family circle), and the
    // unlinked stranger's shelf is empty.
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["specimens"].as_array().expect("specimens").len(), 1);
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&kiddo), None).await;
    assert_eq!(status, 200, "{shelf}");
    let seen = shelf["specimens"].as_array().expect("specimens");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["name"], "Sir Buttons");
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&stranger), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["specimens"].as_array().expect("specimens").len(), 0);

    // The stranger's hands on the bear: edit, portrait, and
    // drop all refuse with the one no-oracle sentence at 404.
    for (path, body) in [
        (
            "/api/v1/teddy/edit",
            json!({ "id": id, "name": "Stolen", "story": "s" }),
        ),
        ("/api/v1/teddy/portrait", json!({ "id": id })),
        ("/api/v1/teddy/drop", json!({ "id": id })),
    ] {
        let (status, refusal) =
            call(&client, base, "POST", path, Some(&stranger), Some(body)).await;
        assert_eq!(status, 404, "{path}: {refusal}");
        assert_eq!(refusal["error"], NO_SUCH);
    }

    // The portrait ask queues — and asking again keeps the
    // first queued moment.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait",
        Some(&knight),
        Some(json!({ "id": id })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["specimen"]["portrait"]["state"], "queued");
    let queued_at = answer["specimen"]["portrait"]["queued_at"]
        .as_u64()
        .expect("queued_at");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait",
        Some(&knight),
        Some(json!({ "id": id })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["specimen"]["portrait"]["queued_at"], queued_at);

    // The child catalogs her own photograph — family accounts
    // are the point of this room, there is no family gate —
    // and the parent's shelf now shows both.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&kiddo),
        Some(json!({
            "photo_path": "kid.jpg",
            "name": "Captain Fox",
            "story": "He sails the bathtub sea.",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["specimens"].as_array().expect("specimens").len(), 2);

    // Rename the bear; the new name stands.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/edit",
        Some(&knight),
        Some(json!({
            "id": id,
            "name": "Sir Buttons the Brave",
            "story": "A bear of great dignity, and braver now.",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["specimen"]["name"], "Sir Buttons the Brave");

    // Drop the bear: the owner's shelf keeps only the fox,
    // and the photograph itself still stands in the Library —
    // dropping a record never touches the photo.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/drop",
        Some(&knight),
        Some(json!({ "id": id })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["ok"], true);
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200, "{shelf}");
    let left = shelf["specimens"].as_array().expect("specimens");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["name"], "Captain Fox");
    assert!(pictures.join("teddy.jpg").exists());

    // teddy.json rests owner-only in the state dir.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("teddy.json"))
            .expect("teddy file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[tokio::test]
async fn catalog_refuses_when_the_pictures_shelf_is_unlit() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    // No library pictures dir in the config: the shelf is
    // unlit on this node, so no photo can stand on it.
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["specimens"].as_array().expect("specimens").len(), 0);

    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({ "photo_path": "teddy.jpg", "name": "Sir Buttons", "story": "s" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(refusal["error"], NO_PHOTO);
}
