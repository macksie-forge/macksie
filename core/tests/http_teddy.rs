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

#[tokio::test]
async fn teddy_kind_tree_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let kiddo = seed_child(dir.path(), "knight", "kiddo", now);
    let stranger = seed_invitee(dir.path(), "knight", "stranger", now);

    let pictures = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    for photo in ["bear.jpg", "bear2.jpg", "capy.jpg", "capy2.jpg", "spare.jpg"] {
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
        ("POST", "/api/v1/teddy/place", Some(json!({ "id": "x", "kind_id": "kind:bears" }))),
        ("POST", "/api/v1/teddy/add-photo", Some(json!({ "id": "x", "photo_path": "bear.jpg" }))),
        ("POST", "/api/v1/teddy/merge", Some(json!({ "id": "x", "into_id": "y" }))),
        ("GET", "/api/v1/teddy/tree", None),
        ("GET", "/api/v1/teddy/kind?id=kind:bears", None),
        ("GET", "/api/v1/teddy/proposals", None),
        ("POST", "/api/v1/teddy/kinds/confirm", Some(json!({ "id": "kind:x" }))),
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
        let (status, refusal) =
            call(&client, base, "GET", "/api/v1/teddy/proposals", Some(token), None).await;
        assert_eq!(status, 403, "{refusal}");
        assert_eq!(refusal["error"], "Only a keeper of kinds can see the kind queue.");
    }
    let (status, queue) =
        call(&client, base, "GET", "/api/v1/teddy/proposals", Some(&knight), None).await;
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
    assert_eq!(refusal["error"], "That shelf does not stand in the catalog.");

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
    let placement = answer["specimen"]["placement"].as_array().expect("placement");
    assert_eq!(placement.len(), 2);
    assert_eq!(placement[1]["from_name"], "Bears");
    assert_eq!(placement[1]["to_name"], "Brown Bear Stuffy");
    assert_eq!(answer["specimen"]["kind_id"], "kind:brown-bear-stuffy");

    // The tree reads whole: the seed's 32 plus the kid's one
    // confirmed kind, and the reader is told he keeps kinds.
    let (status, tree) = call(&client, base, "GET", "/api/v1/teddy/tree", Some(&knight), None).await;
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
    let (status, queue) =
        call(&client, base, "GET", "/api/v1/teddy/proposals", Some(&kiddo), None).await;
    assert_eq!(status, 200, "{queue}");
    assert_eq!(queue["proposals"].as_array().expect("proposals").len(), 0);
}
