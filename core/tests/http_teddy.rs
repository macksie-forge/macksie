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
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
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

#[tokio::test]
async fn teddy_kind_tree_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let kiddo = seed_child(dir.path(), "knight", "kiddo", now);
    let stranger = seed_invitee(dir.path(), "knight", "stranger", now);

    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    for photo in [
        "bear.jpg",
        "bear2.jpg",
        "capy.jpg",
        "capy2.jpg",
        "spare.jpg",
    ] {
        std::fs::write(pictures.join(photo), b"a photographed thing").expect("photo");
    }

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pictures.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no road: every new road refuses the
    // anonymous.
    for (method, path, body) in [
        (
            "POST",
            "/api/v1/teddy/place",
            Some(json!({ "id": "x", "kind_id": "kind:bears" })),
        ),
        (
            "POST",
            "/api/v1/teddy/add-photo",
            Some(json!({ "id": "x", "photo_path": "bear.jpg" })),
        ),
        (
            "POST",
            "/api/v1/teddy/merge",
            Some(json!({ "id": "x", "into_id": "y" })),
        ),
        ("GET", "/api/v1/teddy/tree", None),
        ("GET", "/api/v1/teddy/kind?id=kind:bears", None),
        ("GET", "/api/v1/teddy/proposals", None),
        (
            "POST",
            "/api/v1/teddy/kinds/confirm",
            Some(json!({ "id": "kind:x" })),
        ),
        (
            "POST",
            "/api/v1/teddy/kinds/merge",
            Some(json!({ "from_id": "kind:x", "into_id": "kind:y" })),
        ),
        (
            "POST",
            "/api/v1/teddy/keepers",
            Some(json!({ "member": "kiddo", "grant": true })),
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }

    // The founder catalogs a bear straight onto the Bears
    // shelf, and the shelf reading names him keeper and
    // founder.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({
            "photo_path": "bear.jpg",
            "name": "Barnaby",
            "story": "A bear of the house.",
            "kind_id": "kind:bears",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let bear = &answer["specimen"];
    assert_eq!(bear["kind_id"], "kind:bears");
    assert_eq!(bear["kind"]["name"], "Bears");
    assert_eq!(bear["placement"][0]["to_name"], "Bears");
    let bear_id = bear["id"].as_str().expect("bear id").to_string();
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["you"]["keeper"], true);
    assert_eq!(shelf["you"]["founder"], true);
    let (status, shelf) = call(&client, base, "GET", "/api/v1/teddy", Some(&kiddo), None).await;
    assert_eq!(status, 200, "{shelf}");
    assert_eq!(shelf["you"]["keeper"], false);
    assert_eq!(shelf["you"]["founder"], false);

    // One shelf only: a standing kind and a new kind in the
    // same breath refuse in the road's words. (The photo is
    // proved first, so it must stand on the shelf.)
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({
            "photo_path": "spare.jpg",
            "name": "Spare",
            "story": "s",
            "kind_id": "kind:bears",
            "new_kind": { "name": "Spares", "parent_id": "kind:toys", "line": "l" },
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "Give the thing one shelf: a standing shelf, or a new one — not both."
    );

    // The kid proposes a kind in the same breath as
    // cataloging under it, and the thing stands at once under
    // the unconfirmed kind.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&kiddo),
        Some(json!({
            "photo_path": "capy.jpg",
            "name": "Captain",
            "story": "He is very round.",
            "new_kind": {
                "name": "Capybaras",
                "parent_id": "kind:stuffed-animals",
                "line": "Great round rodents, stuffed.",
            },
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let capy = &answer["specimen"];
    assert_eq!(capy["kind_id"], "kind:capybaras");
    assert_eq!(capy["kind"]["status"], "proposed");
    let capy_id = capy["id"].as_str().expect("capy id").to_string();

    // The kind queue is a keeper's reading: the kid and the
    // stranger are refused in its words.
    for token in [&kiddo, &stranger] {
        let (status, refusal) = call(
            &client,
            base,
            "GET",
            "/api/v1/teddy/proposals",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, 403, "{refusal}");
        assert_eq!(
            refusal["error"],
            "Only a keeper of kinds can see the kind queue."
        );
    }
    let (status, queue) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/proposals",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{queue}");
    let proposals = queue["proposals"].as_array().expect("proposals");
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0]["id"], "kind:capybaras");
    assert_eq!(proposals[0]["specimen_count"], 1);

    // A non-keeper's hands on the keeper roads refuse too.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/kinds/confirm",
        Some(&kiddo),
        Some(json!({ "id": "kind:capybaras" })),
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert_eq!(refusal["error"], "Only a keeper of kinds can do that.");

    // The founder confirms with a rename; the id never moves.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/kinds/confirm",
        Some(&knight),
        Some(json!({ "id": "kind:capybaras", "name": "Capybara Stuffies" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["kind"]["id"], "kind:capybaras");
    assert_eq!(answer["kind"]["name"], "Capybara Stuffies");
    assert_eq!(answer["kind"]["status"], "confirmed");
    assert_eq!(answer["kind"]["confirmed_by"], "knight");

    // An unknown kind page is the shelf sentence at 404.
    let (status, refusal) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:nope",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(
        refusal["error"],
        "That shelf does not stand in the catalog."
    );

    // A second photograph of the bear, years later: the card
    // carries both, each with its year.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/add-photo",
        Some(&knight),
        Some(json!({ "id": bear_id, "photo_path": "bear2.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let photos = answer["specimen"]["photos"].as_array().expect("photos");
    assert_eq!(photos.len(), 2);
    assert_eq!(photos[0]["path"], "bear.jpg");
    assert_eq!(photos[1]["path"], "bear2.jpg");
    assert!(
        photos[1]["added_at"].as_u64().expect("second year")
            >= photos[0]["added_at"].as_u64().expect("first year")
    );

    // The kid photographs the same capybara again and merges
    // the two records into one with both photos.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&kiddo),
        Some(json!({
            "photo_path": "capy2.jpg",
            "name": "Captain, Older",
            "story": "Same bear, more years.",
            "kind_id": "kind:capybaras",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let capy2_id = answer["specimen"]["id"]
        .as_str()
        .expect("capy2 id")
        .to_string();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/merge",
        Some(&kiddo),
        Some(json!({ "id": capy2_id, "into_id": capy_id })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let survivor = &answer["specimen"];
    assert_eq!(survivor["id"], capy_id);
    assert_eq!(survivor["photos"].as_array().expect("photos").len(), 2);
    assert_eq!(survivor["merged_names"][0], "Captain, Older");

    // The Bears kind page shows the bear to its owner and no
    // specimen to a stranger.
    let (status, page) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["kind"]["name"], "Bears");
    assert_eq!(page["kind"]["specimen_count"], 1);
    let shown = page["specimens"].as_array().expect("specimens");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["name"], "Barnaby");
    let child_ids: Vec<&str> = page["children"]
        .as_array()
        .expect("children")
        .iter()
        .map(|child| child["id"].as_str().expect("child id"))
        .collect();
    assert!(child_ids.contains(&"kind:brown-bear-stuffy"));
    let (status, page) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["specimens"].as_array().expect("specimens").len(), 0);
    assert_eq!(page["kind"]["specimen_count"], 0);

    // Place moves the bear under Brown Bear Stuffy, and the
    // move stands in its placement.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/place",
        Some(&knight),
        Some(json!({ "id": bear_id, "kind_id": "kind:brown-bear-stuffy" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let placement = answer["specimen"]["placement"]
        .as_array()
        .expect("placement");
    assert_eq!(placement.len(), 2);
    assert_eq!(placement[1]["from_name"], "Bears");
    assert_eq!(placement[1]["to_name"], "Brown Bear Stuffy");
    assert_eq!(answer["specimen"]["kind_id"], "kind:brown-bear-stuffy");

    // The tree reads whole: the seed's 32 plus the kid's one
    // confirmed kind, and the reader is told he keeps kinds.
    let (status, tree) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/tree",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{tree}");
    assert_eq!(tree["kinds"].as_array().expect("kinds").len(), 33);
    assert_eq!(tree["keeper"], true);

    // Only a founding member opens the keeping: the kid is
    // refused in its words; the founder grants, and the kid
    // reads the (now empty) queue.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/keepers",
        Some(&kiddo),
        Some(json!({ "member": "kiddo", "grant": true })),
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert_eq!(
        refusal["error"],
        "Only a founding member can open kind-keeping to another member."
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/keepers",
        Some(&knight),
        Some(json!({ "member": "kiddo", "grant": true })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["keepers"], json!(["kiddo"]));
    let (status, queue) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/proposals",
        Some(&kiddo),
        None,
    )
    .await;
    assert_eq!(status, 200, "{queue}");
    assert_eq!(queue["proposals"].as_array().expect("proposals").len(), 0);
}

// ---- Slice 3: the public gate (§4) ----

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in bytes {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut named = kind.to_vec();
    named.extend_from_slice(data);
    out.extend_from_slice(&crc32(&named).to_be_bytes());
    out
}

/// A real PNG, built byte by byte (stored-deflate zlib), so
/// the house's first look can truly read it: `skin` paints a
/// large smooth skin-toned region on a plain wall; otherwise
/// a plain object-coloured frame with a darker shape.
fn build_png(skin: bool) -> Vec<u8> {
    let (w, h) = (60u32, 45u32);
    let mut raw = Vec::new();
    for y in 0..h {
        raw.push(0u8);
        for x in 0..w {
            let pixel = if skin && (15..45).contains(&x) && (10..35).contains(&y) {
                [216u8, 172, 138]
            } else if !skin && (20..40).contains(&x) && (15..30).contains(&y) {
                [40u8, 50, 60]
            } else {
                [70u8, 90, 110]
            };
            raw.extend_from_slice(&pixel);
        }
    }
    let mut zlib = vec![0x78u8, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let take = (raw.len() - offset).min(65535);
        let last = offset + take == raw.len();
        zlib.push(if last { 1 } else { 0 });
        zlib.extend_from_slice(&(take as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(take as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + take]);
        offset += take;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = vec![137u8, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
}

#[tokio::test]
async fn teddy_public_gate_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_founder(dir.path(), "dame", now);
    let kiddo = seed_child(dir.path(), "knight", "kiddo", now);
    let stranger = seed_invitee(dir.path(), "knight", "stranger", now);

    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    std::fs::write(pictures.join("bear.png"), build_png(false)).expect("photo");
    std::fs::write(pictures.join("bear2.png"), build_png(false)).expect("photo");
    std::fs::write(pictures.join("fox.png"), build_png(false)).expect("photo");
    std::fs::write(pictures.join("skin.png"), build_png(true)).expect("photo");
    std::fs::write(pictures.join("broken.png"), b"not a picture at all").expect("photo");

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pictures.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // The gate roads refuse the anonymous.
    for (method, path, body) in [
        (
            "POST",
            "/api/v1/teddy/ask",
            Some(json!({ "id": "x", "photo_path": "bear.png" })),
        ),
        (
            "POST",
            "/api/v1/teddy/narrow",
            Some(json!({ "id": "x", "photo_path": "bear.png" })),
        ),
        (
            "POST",
            "/api/v1/teddy/flag",
            Some(json!({ "id": "x", "photo_path": "bear.png" })),
        ),
        ("GET", "/api/v1/teddy/public", None),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }

    // Knight catalogs the bear with two photographs; the kid
    // catalogs the fox.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({ "photo_path": "bear.png", "name": "Barnaby", "story": "s" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let bear_id = answer["specimen"]["id"].as_str().expect("id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/add-photo",
        Some(&knight),
        Some(json!({ "id": bear_id, "photo_path": "bear2.png" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&kiddo),
        Some(json!({ "photo_path": "fox.png", "name": "Fenn", "story": "s" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let fox_id = answer["specimen"]["id"].as_str().expect("id").to_string();

    // A stranger cannot ask for anyone's photo: the one
    // no-oracle sentence at 404.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&stranger),
        Some(json!({ "id": bear_id, "photo_path": "bear.png" })),
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(refusal["error"], NO_SUCH);

    // The owner asks: a photo case opens, the record waits,
    // and the plain object photo raises no flags.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&knight),
        Some(json!({ "id": bear_id, "photo_path": "bear.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let case = &answer["case"];
    assert_eq!(case["kind"], "photo");
    assert_eq!(case["from"], "knight");
    assert_eq!(case["photo"]["specimen_id"], bear_id.as_str());
    assert_eq!(case["photo"]["photo_path"], "bear.png");
    let bear_case = case["id"].as_u64().expect("case id");
    let pubs = answer["specimen"]["publications"]
        .as_array()
        .expect("pubs")
        .clone();
    assert_eq!(pubs[0]["state"], "waiting");
    assert_eq!(pubs[0]["flags"].as_array().expect("flags").len(), 0);

    // Waiting is not public: the shelf is empty.
    let (status, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(shelf["specimens"].as_array().expect("shelf").len(), 0);

    // The founders seat; the dame alone judges the knight's
    // case (a member never judges their own), and YES sets
    // the one cleared photo on the public shelf — the
    // never-asked second photo does not exist out there.
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/seat",
            Some(token),
            Some(json!({ "sit": true })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&dame),
        Some(json!({ "case_id": bear_case, "verdict": "keep", "reason": "Only the bear." })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let shown = shelf["specimens"].as_array().expect("shelf");
    assert_eq!(shown.len(), 1);
    let photos = shown[0]["photos"].as_array().expect("photos");
    assert_eq!(photos.len(), 1);
    assert_eq!(photos[0]["path"], "bear.png");

    // NO holds the second photo back, with the deciding
    // voter's reason standing on the owner's card.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&knight),
        Some(json!({ "id": bear_id, "photo_path": "bear2.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let case2 = answer["case"]["id"].as_u64().expect("case id");
    let (status, _) = call(
        &client, base, "POST", "/api/v1/table/vote", Some(&dame),
        Some(json!({ "case_id": case2, "verdict": "remove", "reason": "A person can be seen in this photo. Public photos show only the thing." })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, shelf_read) =
        call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200);
    let bear = shelf_read["specimens"]
        .as_array()
        .expect("specimens")
        .iter()
        .find(|s| s["id"] == bear_id.as_str())
        .expect("the bear")
        .clone();
    let held = bear["publications"]
        .as_array()
        .expect("pubs")
        .iter()
        .find(|p| p["path"] == "bear2.png")
        .expect("the record")
        .clone();
    assert_eq!(held["state"], "held");
    assert_eq!(
        held["reason"],
        "A person can be seen in this photo. Public photos show only the thing."
    );

    // A member's flag takes the public photo down at once,
    // into a fresh photo case; a YES restores it.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/flag",
        Some(&stranger),
        Some(json!({ "id": bear_id, "photo_path": "bear.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["case"]["kind"], "photo");
    assert_eq!(answer["case"]["flagged_by"], "stranger");
    let case3 = answer["case"]["id"].as_u64().expect("case id");
    let (_, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(shelf["specimens"].as_array().expect("shelf").len(), 0);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&dame),
        Some(json!({ "case_id": case3, "verdict": "keep", "reason": "Only the bear." })),
    )
    .await;
    assert_eq!(status, 200);
    let (_, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(shelf["specimens"].as_array().expect("shelf").len(), 1);

    // A child-identifiable flag rides the Hunt's fast lane:
    // hash and lane on the card, no body, and the photo is
    // down at once. The Hunt's NO holds it with house words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/flag",
        Some(&stranger),
        Some(json!({ "id": bear_id, "photo_path": "bear.png", "child_identifiable": true })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let hunt_case = &answer["case"];
    assert_eq!(hunt_case["kind"], "hunt");
    assert_eq!(hunt_case["category"], "child_safety");
    assert_eq!(hunt_case["body"], "");
    let hash = hunt_case["content_hash"].as_str().expect("hash");
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    let hunt_id = hunt_case["id"].as_u64().expect("case id");
    let (_, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(shelf["specimens"].as_array().expect("shelf").len(), 0);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&dame),
        Some(json!({ "case_id": hunt_id, "verdict": "remove", "reason": "sealed" })),
    )
    .await;
    assert_eq!(status, 200);
    let (_, shelf_read) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    let bear = shelf_read["specimens"]
        .as_array()
        .expect("specimens")
        .iter()
        .find(|s| s["id"] == bear_id.as_str())
        .expect("the bear")
        .clone();
    let held = bear["publications"]
        .as_array()
        .expect("pubs")
        .iter()
        .find(|p| p["path"] == "bear.png")
        .expect("the record")
        .clone();
    assert_eq!(held["state"], "held");
    assert!(
        held["reason"]
            .as_str()
            .expect("reason")
            .contains("held back after a closer look"),
        "{held}"
    );

    // The child's photo: a stranger cannot ask for it; the
    // linked parent can, and only the Table's YES — both
    // seats, the child judging nothing — makes it public.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&stranger),
        Some(json!({ "id": fox_id, "photo_path": "fox.png" })),
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&knight),
        Some(json!({ "id": fox_id, "photo_path": "fox.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["case"]["from"], "kiddo");
    assert_eq!(answer["case"]["flagged_by"], "knight");
    let fox_case = answer["case"]["id"].as_u64().expect("case id");
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/vote",
            Some(token),
            Some(json!({ "case_id": fox_case, "verdict": "keep", "reason": "Only the fox." })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let (_, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    let shown = shelf["specimens"].as_array().expect("shelf");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["name"], "Fenn");

    // Narrowing is the parent's instant hand: the fox leaves
    // the public shelf in the same act, no case, no waiting.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/narrow",
        Some(&knight),
        Some(json!({ "id": fox_id, "photo_path": "fox.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let (_, shelf) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/public",
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(shelf["specimens"].as_array().expect("shelf").len(), 0);

    // The screen's flags ride the ask: the skin-toned photo
    // is flagged as a possible person, and clears nothing.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({ "photo_path": "skin.png", "name": "Sunbather", "story": "s" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let skin_id = answer["specimen"]["id"].as_str().expect("id").to_string();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&knight),
        Some(json!({ "id": skin_id, "photo_path": "skin.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let flags = answer["specimen"]["publications"][0]["flags"]
        .as_array()
        .expect("flags")
        .clone();
    assert!(
        flags.iter().any(|f| f
            .as_str()
            .expect("flag")
            .contains("a person may be in this photo")),
        "{flags:?}"
    );
    assert!(
        answer["case"]["body"]
            .as_str()
            .expect("body")
            .contains("a person may be in this photo")
    );

    // A photo the house cannot read is refused at the ask —
    // no case opens on it.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&knight),
        Some(json!({ "photo_path": "broken.png", "name": "Ghost", "story": "s" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let broken_id = answer["specimen"]["id"].as_str().expect("id").to_string();
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&knight),
        Some(json!({ "id": broken_id, "photo_path": "broken.png" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("could not read that photo"),
        "{refusal}"
    );
}

// TEDDY QUEST slice 4 over HTTP (TEDDY-QUEST.md §1, §5, §6,
// §8 slice 4): the game layer on the wire — the founding
// quests standing for everyone, a founder's open quest
// answered by a lab member with their own thing and the
// duplicate refusal naming it, an offer to a name nobody
// holds refused in plain words, a child's quests coming
// only from their family, shelves lighting after
// cataloging, and the pile: no number at all for the child,
// a true count for a grown reader once a photo clears the
// gate (the slice-3 walk's ask/vote pattern).
#[tokio::test]
async fn teddy_game_layer_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_founder(dir.path(), "dame", now);
    let kiddo = seed_child(dir.path(), "knight", "kiddo", now);
    let pal = seed_invitee(dir.path(), "knight", "pal", now);

    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    std::fs::write(pictures.join("bear.png"), build_png(false)).expect("photo");
    std::fs::write(pictures.join("fox.png"), build_png(false)).expect("photo");

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pictures.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // The game roads refuse the anonymous.
    for (method, path, body) in [
        ("GET", "/api/v1/teddy/quests", None),
        (
            "POST",
            "/api/v1/teddy/quests/offer",
            Some(json!({ "text": "Find a thing." })),
        ),
        (
            "POST",
            "/api/v1/teddy/quests/answer",
            Some(json!({ "quest_id": "quest:1", "specimen_id": "x" })),
        ),
        ("GET", "/api/v1/teddy/shelves", None),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }

    // The founding set stands for everyone, offered by no
    // one, answered by no one yet.
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/quests",
        Some(&pal),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let quests = answer["quests"].as_array().expect("quests");
    assert_eq!(quests.len(), 4);
    let texts: Vec<&str> = quests
        .iter()
        .map(|q| q["text"].as_str().expect("text"))
        .collect();
    assert_eq!(
        texts,
        vec![
            "Find something older than you.",
            "Find a red thing that rolls.",
            "Find a thing that was a gift.",
            "Find the softest thing in your house.",
        ]
    );
    assert!(quests.iter().all(|q| q["offered_by"] == Value::Null));
    assert!(quests.iter().all(|q| q["offered_to"] == Value::Null));
    assert!(quests.iter().all(|q| q["answered"] == Value::Null));
    assert_eq!(answer["offered"].as_array().expect("offered").len(), 0);

    // The founder offers an open quest; it stands for the pal
    // at once, and on the founder's offered list.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/offer",
        Some(&knight),
        Some(json!({ "text": "Find a thing with stripes." })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let quest = &answer["quest"];
    assert_eq!(quest["text"], "Find a thing with stripes.");
    assert_eq!(quest["offered_by"], "knight");
    assert_eq!(quest["offered_to"], Value::Null);
    let quest_id = quest["id"].as_str().expect("quest id").to_string();
    assert!(quest_id.starts_with("quest:"));
    let (_, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/quests",
        Some(&knight),
        None,
    )
    .await;
    let offered = answer["offered"].as_array().expect("offered");
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0]["id"], quest_id.as_str());

    // The offer refusals, in plain words: no words, too many
    // words, a name nobody holds.
    for (body, words) in [
        (json!({ "text": "   " }), "A quest needs its words first."),
        (
            json!({ "text": "q".repeat(201) }),
            "That quest is too long. A quest is a small, kind errand.",
        ),
        (
            json!({ "text": "Find a ghost.", "to": "ghost" }),
            "There is no member by that name in this house.",
        ),
    ] {
        let (status, refusal) = call(
            &client,
            base,
            "POST",
            "/api/v1/teddy/quests/offer",
            Some(&knight),
            Some(body),
        )
        .await;
        assert_eq!(status, 400, "{refusal}");
        assert_eq!(refusal["error"], words);
    }

    // A child's quests come from their family: the pal is
    // refused; the linked parent is not, and the quest then
    // stands for the child alone.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/offer",
        Some(&pal),
        Some(json!({ "text": "Find a soft thing.", "to": "kiddo" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "Quests for a child come from their family."
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/offer",
        Some(&knight),
        Some(json!({ "text": "Find a soft thing.", "to": "kiddo" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["quest"]["offered_to"], "kiddo");
    let kid_quest_id = answer["quest"]["id"]
        .as_str()
        .expect("quest id")
        .to_string();
    let (_, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/quests",
        Some(&kiddo),
        None,
    )
    .await;
    assert!(
        answer["quests"]
            .as_array()
            .expect("quests")
            .iter()
            .any(|q| q["id"] == kid_quest_id.as_str())
    );
    let (_, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/quests",
        Some(&pal),
        None,
    )
    .await;
    assert!(
        answer["quests"]
            .as_array()
            .expect("quests")
            .iter()
            .all(|q| q["id"] != kid_quest_id.as_str())
    );

    // The pal catalogs a bear under Bears and answers the
    // founder's open quest with it: the mark stands on the
    // thing's card and on the pal's quest reading.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&pal),
        Some(json!({
            "photo_path": "bear.png",
            "name": "Stripes",
            "story": "s",
            "kind_id": "kind:bears",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let bear_id = answer["specimen"]["id"].as_str().expect("id").to_string();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/answer",
        Some(&pal),
        Some(json!({ "quest_id": quest_id, "specimen_id": bear_id })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["quest"]["id"], quest_id.as_str());
    assert_eq!(answer["quest"]["answered"]["specimen_id"], bear_id.as_str());
    assert_eq!(answer["quest"]["answered"]["specimen_name"], "Stripes");
    let marks = answer["specimen"]["quests"].as_array().expect("marks");
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0]["id"], quest_id.as_str());
    assert_eq!(marks[0]["text"], "Find a thing with stripes.");
    assert_eq!(marks[0]["offered_by"], "knight");

    // Answering again hears the duplicate refusal, naming
    // the thing that carries the mark.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/answer",
        Some(&pal),
        Some(json!({ "quest_id": quest_id, "specimen_id": bear_id })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"],
        "You have answered this quest — Stripes carries its mark."
    );

    // The no-oracle sentence covers the rest alike: another
    // member's thing, an unknown quest, and a quest that does
    // not stand for the caller.
    for body in [
        json!({ "quest_id": quest_id, "specimen_id": bear_id }),
        json!({ "quest_id": "quest:999", "specimen_id": bear_id }),
    ] {
        let (status, refusal) = call(
            &client,
            base,
            "POST",
            "/api/v1/teddy/quests/answer",
            Some(&knight),
            Some(body),
        )
        .await;
        assert_eq!(status, 404, "{refusal}");
        assert_eq!(refusal["error"], NO_SUCH);
    }
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/quests/answer",
        Some(&pal),
        Some(json!({ "quest_id": kid_quest_id, "specimen_id": bear_id })),
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(refusal["error"], NO_SUCH);

    // Shelves light after cataloging: the pal's bear lights
    // the Bears hole on their own shelf; the knight's own
    // shelf stays dark there, and their family shelf — which
    // reaches the child, not the pal — stays dark too, until
    // the child catalogs a bear of their own.
    let hole_lit = |answer: &Value, scope: &str, shelf: &str, hole: &str| -> bool {
        answer[scope]
            .as_array()
            .expect("shelves")
            .iter()
            .find(|s| s["kind_id"] == shelf)
            .unwrap_or_else(|| panic!("{shelf} stands in {scope}"))["holes"]
            .as_array()
            .expect("holes")
            .iter()
            .find(|h| h["kind_id"] == hole)
            .unwrap_or_else(|| panic!("{hole} stands on {shelf}"))["lit"]
            .as_bool()
            .expect("lit")
    };
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/shelves",
        Some(&pal),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert!(hole_lit(
        &answer,
        "mine",
        "kind:stuffed-animals",
        "kind:bears"
    ));
    assert!(!hole_lit(
        &answer,
        "mine",
        "kind:stuffed-animals",
        "kind:dolls"
    ));
    let (_, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/shelves",
        Some(&knight),
        None,
    )
    .await;
    assert!(!hole_lit(
        &answer,
        "mine",
        "kind:stuffed-animals",
        "kind:bears"
    ));
    assert!(!hole_lit(
        &answer,
        "family",
        "kind:stuffed-animals",
        "kind:bears"
    ));
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/catalog",
        Some(&kiddo),
        Some(json!({
            "photo_path": "fox.png",
            "name": "Cubby",
            "story": "s",
            "kind_id": "kind:brown-bear-stuffy",
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let (_, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/shelves",
        Some(&knight),
        None,
    )
    .await;
    // The child's cub stands under Brown Bear Stuffy, so the
    // family scope lights Bears by descent — and the
    // knight's own shelf still does not.
    assert!(hole_lit(
        &answer,
        "family",
        "kind:stuffed-animals",
        "kind:bears"
    ));
    assert!(hole_lit(
        &answer,
        "family",
        "kind:bears",
        "kind:brown-bear-stuffy"
    ));
    assert!(!hole_lit(
        &answer,
        "mine",
        "kind:stuffed-animals",
        "kind:bears"
    ));

    // The pile: the child reads no number at all; a grown
    // reader counts zero while nothing stands public.
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&kiddo),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["pile"], Value::Null);
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["pile"], 0);

    // The pal asks for the bear's photo; both founders judge
    // (the case is the pal's, so both seats are eligible),
    // and YES sets the pile at one for grown readers — while
    // the child's reading still carries no number.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/ask",
        Some(&pal),
        Some(json!({ "id": bear_id, "photo_path": "bear.png" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let case_id = answer["case"]["id"].as_u64().expect("case id");
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/seat",
            Some(token),
            Some(json!({ "sit": true })),
        )
        .await;
        assert_eq!(status, 200);
    }
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/vote",
            Some(token),
            Some(json!({ "case_id": case_id, "verdict": "keep", "reason": "Only the bear." })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["pile"], 1);
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/kind?id=kind:bears",
        Some(&kiddo),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["pile"], Value::Null);
}

/// A call carrying the bridge word instead of a member
/// session: the portrait hand's roads open to that word
/// alone.
async fn call_word(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    word: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    if let Some(word) = word {
        request = request.header("x-bridge-secret", word);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

const BRIDGE_WORD: &str = "a long enough bridge word for the lab";

#[tokio::test]
async fn teddy_portrait_making_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    // The node's operator word, set before the Core wakes.
    let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
    store.set_bridge_word(BRIDGE_WORD).expect("bridge word");

    // Two decodable photographs: a plain thing, and one with
    // a large smooth skin-tone region standing in it.
    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    let bear_png = build_png(false);
    std::fs::write(pictures.join("bear.png"), &bear_png).expect("bear photo");
    std::fs::write(pictures.join("held.png"), build_png(true)).expect("held photo");

    let core = spawn_core(
        dir.path(),
        json!({ "library_pictures_dir": pictures.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Catalog both things and ask for both portraits.
    let mut ids = Vec::new();
    for (photo, name) in [("bear.png", "Sir Buttons"), ("held.png", "The Held Thing")] {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            "/api/v1/teddy/catalog",
            Some(&knight),
            Some(json!({ "photo_path": photo, "name": name, "story": "s" })),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        let id = answer["specimen"]["id"].as_str().expect("id").to_string();
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/teddy/portrait",
            Some(&knight),
            Some(json!({ "id": id })),
        )
        .await;
        assert_eq!(status, 200);
        ids.push(id);
    }
    let (bear_id, held_id) = (ids[0].clone(), ids[1].clone());

    // The hand's roads open to the bridge word alone: no
    // word, a wrong word, and a member session all refuse.
    for word in [None, Some("the wrong word entirely")] {
        let (status, _) = call_word(
            &client,
            base,
            "GET",
            "/api/v1/teddy/portrait-queue",
            word,
            None,
        )
        .await;
        assert_eq!(status, 401, "word: {word:?}");
    }
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/teddy/portrait-queue",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 401);

    // The work list carries both asks, oldest first, each
    // with the photograph it is made from.
    let (status, answer) = call_word(
        &client,
        base,
        "GET",
        "/api/v1/teddy/portrait-queue",
        Some(BRIDGE_WORD),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let work = answer["work"].as_array().expect("work list");
    assert_eq!(work.len(), 2);
    assert_eq!(work[0]["owner"], "knight");
    assert_eq!(work[0]["source_path"], "bear.png");
    assert_eq!(work[1]["source_path"], "held.png");

    // The bear's photograph is released whole — the exact
    // bytes that stand on the shelf.
    let (status, answer) = call_word(
        &client,
        base,
        "GET",
        &format!("/api/v1/teddy/portrait-source?owner=knight&id={bear_id}"),
        Some(BRIDGE_WORD),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let released = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        answer["data"].as_str().expect("data"),
    )
    .expect("released bytes");
    assert_eq!(released, bear_png);

    // The held thing's photograph is never released: the
    // first look holds the ask, with its words, and the
    // answer carries no bytes at all.
    let (status, answer) = call_word(
        &client,
        base,
        "GET",
        &format!("/api/v1/teddy/portrait-source?owner=knight&id={held_id}"),
        Some(BRIDGE_WORD),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["held"], true);
    assert!(answer["data"].is_null());
    assert!(
        answer["reason"]
            .as_str()
            .expect("reason")
            .contains("A person may be in this photograph"),
        "{answer}"
    );
    let (status, answer) = call(&client, base, "GET", "/api/v1/teddy", Some(&knight), None).await;
    assert_eq!(status, 200);
    let held = answer["specimens"]
        .as_array()
        .expect("specimens")
        .iter()
        .find(|specimen| specimen["id"] == held_id)
        .expect("the held thing");
    assert_eq!(held["portrait"]["state"], "held");
    assert!(
        held["portrait"]["held_reason"]
            .as_str()
            .expect("held words")
            .contains("just the thing"),
        "{held}"
    );
    // A held ask cannot be fulfilled.
    let (status, refusal) = call_word(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait-fulfill",
        Some(BRIDGE_WORD),
        Some(json!({
            "owner": "knight", "id": held_id, "maker": "the lab hand",
            "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bear_png),
        })),
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(refusal["error"], NO_SUCH);

    // Garbage art is refused before anything lands, and the
    // ask still stands queued.
    let (status, refusal) = call_word(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait-fulfill",
        Some(BRIDGE_WORD),
        Some(json!({
            "owner": "knight", "id": bear_id, "maker": "the lab hand",
            "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"not a picture"),
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(refusal["error"], "A portrait is a PNG or a JPEG picture.");

    // The making lands: the portrait stands on the pictures
    // shelf under Portraits/, and the record stands ready
    // with its maker and the label words.
    let (status, answer) = call_word(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait-fulfill",
        Some(BRIDGE_WORD),
        Some(json!({
            "owner": "knight", "id": bear_id, "maker": "the lab hand",
            "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bear_png),
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let portrait = &answer["specimen"]["portrait"];
    assert_eq!(portrait["state"], "ready");
    let portrait_path = portrait["path"]
        .as_str()
        .expect("portrait path")
        .to_string();
    assert!(
        portrait_path.starts_with("Portraits/portrait-"),
        "{portrait_path}"
    );
    assert_eq!(portrait["maker"], "the lab hand");
    assert_eq!(portrait["makes"], 1);
    assert_eq!(portrait["label"], "generated portrait");
    assert!(
        pictures.join(&portrait_path).is_file(),
        "the portrait stands on the shelf"
    );
    // The queue now holds nothing: the bear is made and the
    // held thing is held.
    let (status, answer) = call_word(
        &client,
        base,
        "GET",
        "/api/v1/teddy/portrait-queue",
        Some(BRIDGE_WORD),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["work"].as_array().expect("work").len(), 0);

    // A re-making: asking again queues, the first portrait
    // stands on the card meanwhile, and the second making
    // replaces it with the count risen.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait",
        Some(&knight),
        Some(json!({ "id": bear_id })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["specimen"]["portrait"]["state"], "queued");
    assert_eq!(answer["specimen"]["portrait"]["path"], portrait_path);
    let (status, answer) = call_word(
        &client,
        base,
        "POST",
        "/api/v1/teddy/portrait-fulfill",
        Some(BRIDGE_WORD),
        Some(json!({
            "owner": "knight", "id": bear_id, "maker": "the lab hand",
            "data": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bear_png),
        })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["specimen"]["portrait"]["state"], "ready");
    assert_eq!(answer["specimen"]["portrait"]["makes"], 2);
}
