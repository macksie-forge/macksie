//! THE SHELF PUBLISHER over HTTP (run #20): a real Core whose
//! node identity is its own, while its config names a different
//! member for the public shelves — `shelf_member_name` for Ivy,
//! Harp, and Herald, and run #18's `plaza_member_name` for the
//! Plaza's speaking roads. The split this suite proves:
//!   (a) content created on the shelves reads as the named
//!       publisher's on Ivy, Harp, and Herald (and the Plaza's
//!       topics and posts read as the Plaza publisher's);
//!   (b) the Library's private shelves stay the shelf owner's
//!       (`backup_member_name`) — the publisher is refused them;
//!   (c) sync ownership does not move: the planner slice the
//!       sync layer serves is still the served member's, and
//!       one member's planner never shows to the other;
//!   (d) with the settings unset, shelf and Plaza publishing
//!       follow the node identity, exactly as before.
//! Run #22 adds the Plaza speaking half of the founder's ruling:
//!   (e) the Plaza's speaking roads (topics, posts, replies,
//!       comments) also sign as the served member when a request
//!       names them with `as_member` — maxwell posts on the Plaza
//!       in his own name beside the publisher — while any other
//!       name is refused, and the private roads keep their rules.
//! Lab accounts only; tempdirs throughout; production state is
//! never touched.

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

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The smallest MP4-shaped payload Ivy accepts (the http_ivy.rs
/// box builder, shortened): an ftyp, a moov, and an mdat.
fn mp4(tag: &str) -> Vec<u8> {
    fn bx(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }
    let mut v = bx(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
    v.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &[0u8; 100])));
    v.extend_from_slice(&bx(b"mdat", tag.as_bytes()));
    v
}

// ----- boot (the http_library_plaza.rs pattern) -----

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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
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

// ----- small wire helpers (the http_library_plaza.rs shape) -----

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

/// The identity `member` would publish as on this node: the
/// member's name wearing the node identity's own domain.
fn publisher_of(node_identity: &str, member: &str) -> String {
    match node_identity.split_once('.') {
        Some((_, domain)) => format!("{member}.{domain}"),
        None => member.to_string(),
    }
}

async fn node_identity(client: &reqwest::Client, base: &str, node: &str) -> String {
    let (status, identity) = call(client, base, "GET", "/api/v1/identity", Some(node), None).await;
    assert_eq!(status, 200, "identity road: {identity}");
    identity["identity"]
        .as_str()
        .expect("identity string")
        .to_string()
}

/// One film, one track, one show with an episode, one Herald
/// work, and one Plaza topic with its opening post, all created
/// through the node's own roads. Returns the author/creator/
/// founder strings the public reads carry.
async fn load_one_of_each(
    client: &reqwest::Client,
    base: &str,
    node: &str,
) -> (String, String, String, String, String) {
    // Ivy.
    let (status, video) = call(
        client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node),
        Some(json!({
            "title": "A Lab Film",
            "description": "a lab clip",
            "format": "short",
            "duration_seconds": 10,
            "audience": "public",
            "rights_attested": true,
            "adult_content": false,
            "file_name": "clip.mp4",
            "file_base64": b64(&mp4("lab")),
            "width": 720,
            "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "ivy create: {video}");
    let ivy_author = video["author_identity"]
        .as_str()
        .expect("ivy author")
        .to_string();

    // Harp: a track, then a show with one episode (episode audio
    // rides the Vault road first, as the loader does it live).
    let (status, track) = call(
        client,
        base,
        "POST",
        "/api/v1/harp/tracks",
        Some(node),
        Some(json!({
            "title": "A Lab Track",
            "audio_ref": "lab-audio-ref",
            "kind": "music",
            "duration_seconds": 42,
        })),
    )
    .await;
    assert_eq!(status, 200, "harp track create: {track}");
    let harp_creator = track["creator_identity"]
        .as_str()
        .expect("harp creator")
        .to_string();

    let (status, file) = call(
        client,
        base,
        "POST",
        "/api/v1/files",
        Some(node),
        Some(json!({
            "file_name": "episode.mp3",
            "content_type": "audio/mpeg",
            "content_base64": b64(b"ID3\x03\x00\x00\x00\x00\x00\x00lab episode"),
            "visibility": "private",
        })),
    )
    .await;
    assert_eq!(status, 200, "vault upload: {file}");
    let file_id = file["file_id"].as_str().expect("file id").to_string();

    let (status, show) = call(
        client,
        base,
        "POST",
        "/api/v1/harp/my-shows",
        Some(node),
        Some(json!({
            "title": "A Lab Show",
            "description": "a lab audiobook",
            "author": "A. Lab",
            "language": "en",
            "categories": ["audiobook"],
        })),
    )
    .await;
    assert_eq!(status, 200, "harp show create: {show}");
    assert_eq!(
        show["creator_identity"].as_str().expect("show creator"),
        harp_creator,
        "the show's creator is the track's creator"
    );
    let show_id = show["show_id"].as_str().expect("show id").to_string();
    let (status, episode) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/harp/my-shows/{show_id}/episodes"),
        Some(node),
        Some(json!({
            "title": "Chapter One",
            "description": "",
            "audio_file_id": file_id,
            "duration_seconds": 60,
        })),
    )
    .await;
    assert_eq!(status, 200, "harp episode add: {episode}");
    // The creator's own list reads the show back — the road the
    // loader walks right after creating it.
    let (status, mine) = call(
        client,
        base,
        "GET",
        "/api/v1/harp/my-shows",
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 200, "my shows: {mine}");
    assert_eq!(mine.as_array().map(Vec::len), Some(1), "one created show");

    // Herald: a draft, then publish it.
    let (status, publication) = call(
        client,
        base,
        "POST",
        "/api/v1/herald/publications",
        Some(node),
        Some(json!({
            "kind": "article",
            "title": "A Lab Work",
            "summary": "a lab summary",
            "body": "the lab work's body",
        })),
    )
    .await;
    assert_eq!(status, 200, "herald create: {publication}");
    let herald_author = publication["author_identity"]
        .as_str()
        .expect("herald author")
        .to_string();
    let publication_id = publication["publication_id"]
        .as_str()
        .expect("publication id")
        .to_string();
    let (status, published) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/herald/publications/{publication_id}/publish"),
        Some(node),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "herald publish: {published}");

    // Plaza: a topic and its opening post.
    let (status, topic) = call(
        client,
        base,
        "POST",
        "/api/v1/plaza/topics",
        Some(node),
        Some(json!({
            "name": "A Lab Topic",
            "rules": "Be kind; name your sources.",
        })),
    )
    .await;
    assert_eq!(status, 200, "plaza topic create: {topic}");
    let plaza_founder = topic["founder_identity"]
        .as_str()
        .expect("plaza founder")
        .to_string();
    let topic_id = topic["topic_id"].as_str().expect("topic id").to_string();
    let (status, post) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        Some(node),
        Some(json!({ "body": "the opening words" })),
    )
    .await;
    assert_eq!(status, 200, "plaza post create: {post}");
    assert_eq!(
        post["author_identity"].as_str().unwrap_or_default(),
        plaza_founder,
        "the opening post carries the topic founder's name"
    );

    (
        ivy_author,
        harp_creator,
        herald_author,
        plaza_founder,
        show_id,
    )
}

#[tokio::test]
async fn shelf_publisher_signs_the_shelves_and_nothing_else() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let maxwell = seed_invitee(dir.path(), "knight", "maxwell", now);

    let pictures: PathBuf = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures root");
    std::fs::write(pictures.join("harbor.jpg"), b"\xff\xd8harbor").expect("write jpeg");

    // The run #20 shape, mirroring the live desks: maxwell owns
    // the shelves and the sync; knight publishes the Plaza
    // (run #18) and now the public shelves too (run #20).
    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "backup_member_name": "maxwell",
            "plaza_member_name": "knight",
            "shelf_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let node = node_token(dir.path());
    let node = node.as_str();
    let identity = node_identity(&client, base, node).await;
    let knight_identity = publisher_of(&identity, "knight");
    assert_ne!(
        knight_identity, identity,
        "the lab node's identity is not knight's"
    );

    // (a) The shelves and the Plaza read as knight's.
    let (ivy, harp, herald, plaza, _show) = load_one_of_each(&client, base, node).await;
    assert_eq!(ivy, knight_identity, "ivy author");
    assert_eq!(harp, knight_identity, "harp creator");
    assert_eq!(herald, knight_identity, "herald author");
    assert_eq!(plaza, knight_identity, "plaza founder");
    let (status, public) = call(
        &client,
        base,
        "GET",
        "/api/v1/ivy/public/videos",
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        public[0]["author_identity"], knight_identity,
        "public ivy author"
    );
    let (status, published) = call(
        &client,
        base,
        "GET",
        "/api/v1/herald/publications",
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        published["publications"][0]["author_identity"], knight_identity,
        "public herald author"
    );

    // (b) The private shelves stay maxwell's: he reads them, the
    // publisher is refused, exactly as run #18 left it.
    let (status, summary) = call(
        &client,
        base,
        "GET",
        "/api/v1/library",
        Some(maxwell.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200, "shelf owner summary: {summary}");
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/library",
        Some(knight.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 403, "publisher refused the shelves: {answer}");

    // (c) Sync ownership did not move: the sync layer still
    // resolves the served member (maxwell) as the owner of the
    // planner/contacts/saves slices, and maxwell's planner is
    // his alone — knight's session never sees it.
    assert_eq!(
        macksie_core::sync::sync_owner_for(&identity, Some("maxwell")),
        Some("maxwell".to_string()),
        "sync owner is the served member, not the shelf publisher"
    );
    let (status, list) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(maxwell.as_str()),
        Some(json!({ "name": "Maxwell's list", "kind": "list" })),
    )
    .await;
    assert_eq!(status, 200, "maxwell planner create: {list}");
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists",
        Some(maxwell.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let names: Vec<&str> = mine["lists"]
        .as_array()
        .map(|lists| lists.iter().filter_map(|l| l["name"].as_str()).collect())
        .unwrap_or_default();
    assert!(
        names.contains(&"Maxwell's list"),
        "maxwell reads his list: {mine}"
    );
    let (status, his) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists",
        Some(knight.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let names: Vec<&str> = his["lists"]
        .as_array()
        .map(|lists| lists.iter().filter_map(|l| l["name"].as_str()).collect())
        .unwrap_or_default();
    assert!(
        !names.contains(&"Maxwell's list"),
        "knight never sees maxwell's planner: {his}"
    );
}

#[tokio::test]
async fn shelf_publisher_unset_follows_the_node_identity() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let _knight = seed_founder(dir.path(), "knight", now);
    let _maxwell = seed_invitee(dir.path(), "knight", "maxwell", now);

    // (d) No shelf_member_name, no plaza_member_name: today's
    // behaviour, untouched — everything signs as the node.
    let core = spawn_core(dir.path(), json!({ "backup_member_name": "maxwell" })).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let node = node_token(dir.path());
    let node = node.as_str();
    let identity = node_identity(&client, base, node).await;

    let (ivy, harp, herald, plaza, _show) = load_one_of_each(&client, base, node).await;
    assert_eq!(ivy, identity, "ivy author is the node");
    assert_eq!(harp, identity, "harp creator is the node");
    assert_eq!(herald, identity, "herald author is the node");
    assert_eq!(plaza, identity, "plaza founder is the node");
}

#[tokio::test]
async fn plaza_speaking_roads_open_to_the_served_member() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let maxwell = seed_invitee(dir.path(), "knight", "maxwell", now);

    let pictures: PathBuf = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures root");
    std::fs::write(pictures.join("harbor.jpg"), b"\xff\xd8harbor").expect("write jpeg");

    // The live desks' shape (runs #18/#20): maxwell is the member
    // this house serves, knight publishes the shelves and the
    // Plaza. Run #22: the Plaza's speaking roads also take
    // maxwell's name when a request asks for it.
    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "backup_member_name": "maxwell",
            "plaza_member_name": "knight",
            "shelf_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let node = node_token(dir.path());
    let node = node.as_str();
    let identity = node_identity(&client, base, node).await;
    let knight_identity = publisher_of(&identity, "knight");
    let maxwell_identity = publisher_of(&identity, "maxwell");

    // The default stands: no name, the publisher signs.
    let (status, topic) = call(
        &client,
        base,
        "POST",
        "/api/v1/plaza/topics",
        Some(node),
        Some(json!({ "name": "The Publisher's Corner", "rules": "Be kind." })),
    )
    .await;
    assert_eq!(status, 200, "default topic: {topic}");
    assert_eq!(
        topic["founder_identity"], knight_identity,
        "default founder"
    );
    let topic_id = topic["topic_id"].as_str().expect("topic id").to_string();

    // The served member founds a topic in his own name.
    let (status, topic) = call(
        &client,
        base,
        "POST",
        "/api/v1/plaza/topics",
        Some(node),
        Some(json!({
            "name": "The First User's Corner",
            "rules": "Be kind.",
            "as_member": "maxwell",
        })),
    )
    .await;
    assert_eq!(status, 200, "maxwell topic: {topic}");
    assert_eq!(
        topic["founder_identity"], maxwell_identity,
        "maxwell founder"
    );
    let maxwell_topic_id = topic["topic_id"].as_str().expect("topic id").to_string();

    // Posts: the publisher in the publisher's topic, the served
    // member in his own, and the member answering the publisher
    // (a plain post and a threaded reply) in the publisher's.
    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        Some(node),
        Some(json!({ "body": "the publisher opens" })),
    )
    .await;
    assert_eq!(status, 200, "publisher post: {post}");
    assert_eq!(
        post["author_identity"], knight_identity,
        "publisher post author"
    );
    let knight_post_id = post["post_id"].as_str().expect("post id").to_string();

    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/topics/{maxwell_topic_id}/posts"),
        Some(node),
        Some(json!({ "body": "the first user opens", "as_member": "maxwell" })),
    )
    .await;
    assert_eq!(status, 200, "maxwell post: {post}");
    assert_eq!(
        post["author_identity"], maxwell_identity,
        "maxwell post author"
    );

    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        Some(node),
        Some(json!({ "body": "the first user answers", "as_member": "maxwell" })),
    )
    .await;
    assert_eq!(status, 200, "maxwell answer: {post}");
    assert_eq!(
        post["author_identity"], maxwell_identity,
        "maxwell answer author"
    );

    let (status, reply) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        Some(node),
        Some(json!({
            "body": "a threaded reply",
            "parent_post_id": knight_post_id,
            "as_member": "maxwell",
        })),
    )
    .await;
    assert_eq!(status, 200, "maxwell reply: {reply}");
    assert_eq!(
        reply["author_identity"], maxwell_identity,
        "maxwell reply author"
    );

    // Comments: the member comments in his name; the publisher
    // comments in the publisher's.
    let (status, comment) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/posts/{knight_post_id}/comments"),
        Some(node),
        Some(json!({ "body": "the first user comments", "as_member": "maxwell" })),
    )
    .await;
    assert_eq!(status, 200, "maxwell comment: {comment}");
    assert_eq!(
        comment["author_identity"], maxwell_identity,
        "maxwell comment author"
    );

    let (status, comment) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/plaza/posts/{knight_post_id}/comments"),
        Some(node),
        Some(json!({ "body": "the publisher comments" })),
    )
    .await;
    assert_eq!(status, 200, "publisher comment: {comment}");
    assert_eq!(
        comment["author_identity"], knight_identity,
        "publisher comment author"
    );

    // No third name may be spoken in — not another member's, not
    // a stranger's — on any speaking road.
    for (path, body) in [
        (
            "/api/v1/plaza/topics".to_string(),
            json!({ "name": "A Borrowed Name", "rules": "Be kind.", "as_member": "someoneelse" }),
        ),
        (
            format!("/api/v1/plaza/topics/{topic_id}/posts"),
            json!({ "body": "borrowed words", "as_member": "someoneelse" }),
        ),
        (
            format!("/api/v1/plaza/posts/{knight_post_id}/comments"),
            json!({ "body": "borrowed words", "as_member": "someoneelse" }),
        ),
    ] {
        let (status, answer) = call(&client, base, "POST", &path, Some(node), Some(body)).await;
        assert_eq!(status, 403, "borrowed name refused on {path}: {answer}");
        assert_eq!(
            answer["error"],
            macksie_core::plaza::PLAZA_AUTHOR_WORDS,
            "the refusal speaks plainly on {path}"
        );
    }

    // The read-back carries both names, exactly where they spoke.
    let (status, posts) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let authors: Vec<&str> = posts
        .as_array()
        .expect("posts array")
        .iter()
        .filter_map(|p| p["author_identity"].as_str())
        .collect();
    assert_eq!(
        authors.iter().filter(|a| **a == knight_identity).count(),
        1,
        "one publisher post: {posts}"
    );
    assert_eq!(
        authors.iter().filter(|a| **a == maxwell_identity).count(),
        2,
        "two served-member posts (answer + reply): {posts}"
    );

    // And the private roads did not move: the publisher is still
    // refused the served member's shelves (run #18's split).
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/library",
        Some(knight.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 403, "publisher still refused the shelves: {answer}");
    let (status, _summary) = call(
        &client,
        base,
        "GET",
        "/api/v1/library",
        Some(maxwell.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200, "the served member still reads his shelves");
}
