//! THE LIBRARY over HTTP (PHOTOS-AND-FILES.md §§2, 5;
//! completion item (f), Core half): a real Core and two lab
//! members walking the whole road on the wire — the summary's
//! honest counts, the timeline, an upload stripped at the door
//! and read back by Range, the files tree, albums and labels —
//! plus a second, unlit Core that answers in plain words.
//! Lab accounts only; the whole road runs in tempdirs and the
//! production state is never touched.

use base64::Engine as _;
use macksie_core::accounts;
use macksie_core::library::LIBRARY_OWNER_WORDS;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

/// A minimal honest MPEG-TS body: two 188-byte packets, each opening
/// with the 0x47 sync byte the content sniff (run 9 lane E) checks.
fn ts_fixture() -> Vec<u8> {
    let mut out = Vec::with_capacity(376);
    for _ in 0..2 {
        out.push(0x47);
        out.extend(std::iter::repeat(0xFF).take(187));
    }
    out
}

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

async fn upload(
    client: &reqwest::Client,
    base: &str,
    token: Option<&str>,
    query: &str,
    bytes: Vec<u8>,
) -> (u16, Value) {
    let mut request = client
        .post(format!("{base}/api/v1/library/upload?{query}"))
        .body(bytes);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("upload");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

// ----- synthetic pictures (mirrors the module's fixtures) -----

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut seg = vec![0xFF, marker];
    seg.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    seg.extend_from_slice(payload);
    seg
}

fn jpeg_with_exif() -> (Vec<u8>, Vec<u8>) {
    let mut full = vec![0xFF, 0xD8];
    let mut clean = vec![0xFF, 0xD8];
    let app0 = segment(0xE0, b"JFIF\0");
    full.extend_from_slice(&app0);
    clean.extend_from_slice(&app0);
    full.extend_from_slice(&segment(0xE1, b"Exif\0\0GPSDATA"));
    full.extend_from_slice(&segment(0xFE, b"a comment"));
    let dqt = segment(0xDB, &[7u8; 16]);
    full.extend_from_slice(&dqt);
    clean.extend_from_slice(&dqt);
    let tail = [0xFF, 0xDA, 0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9];
    full.extend_from_slice(&tail);
    clean.extend_from_slice(&tail);
    (full, clean)
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(payload);
    chunk.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    chunk
}

fn png_with_text() -> (Vec<u8>, Vec<u8>) {
    let signature = [137, 80, 78, 71, 13, 10, 26, 10];
    let ihdr = png_chunk(b"IHDR", &[0u8; 13]);
    let idat = png_chunk(b"IDAT", &[1, 2, 3, 4]);
    let iend = png_chunk(b"IEND", &[]);
    let mut full = signature.to_vec();
    full.extend_from_slice(&ihdr);
    full.extend_from_slice(&png_chunk(b"tEXt", b"GPS\0somewhere"));
    full.extend_from_slice(&idat);
    full.extend_from_slice(&iend);
    let mut clean = signature.to_vec();
    clean.extend_from_slice(&ihdr);
    clean.extend_from_slice(&idat);
    clean.extend_from_slice(&iend);
    (full, clean)
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(path, bytes).expect("write fixture");
}

#[tokio::test]
async fn library_round_trip_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let _dame = seed_invitee(dir.path(), "knight", "dame", now);

    // The shelves: plain folders in a scratch tree.
    let pictures: PathBuf = dir.path().join("pics");
    let files: PathBuf = dir.path().join("docs");
    let (jpeg_full, jpeg_clean) = jpeg_with_exif();
    write(&pictures.join("trip/first.jpg"), &jpeg_full);
    write(&pictures.join("plain.jpg"), &jpeg_clean);
    write(&pictures.join(".hidden/secret.jpg"), b"x");
    write(&pictures.join(".stversions/old.jpg"), b"x");
    write(&pictures.join(".syncthing.first.jpg.tmp"), b"x");
    write(&files.join("note.txt"), b"hello house");
    write(&files.join("sub/nested.txt"), b"nested words");

    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "library_files_dir": files.to_string_lossy(),
            // F1 fixture: knight is this lab Core's owner, so the
            // Library roads answer him; dame (seeded above) is not.
            "backup_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let knight = knight.as_str();

    // Tokenless: every library road refuses 401.
    for (method, path, body) in [
        ("GET", "/api/v1/library", None),
        ("GET", "/api/v1/library/photos", None),
        ("GET", "/api/v1/library/files", None),
        (
            "GET",
            "/api/v1/library/bytes?shelf=pictures&path=plain.jpg",
            None,
        ),
        ("POST", "/api/v1/library/rescan", None),
        ("GET", "/api/v1/library/albums", None),
        (
            "POST",
            "/api/v1/library/albums",
            Some(json!({ "name": "x" })),
        ),
        (
            "POST",
            "/api/v1/library/label",
            Some(json!({ "shelf": "pictures", "path": "plain.jpg", "labels": [] })),
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "tokenless {method} {path}");
    }
    let (status, _) = upload(&client, base, None, "shelf=pictures&name=x.jpg", vec![1]).await;
    assert_eq!(status, 401, "tokenless upload");

    // The summary counts only what the scan keeps.
    let (status, summary) = call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
    assert_eq!(status, 200, "summary: {summary}");
    assert_eq!(summary["pictures"]["lit"], true);
    assert_eq!(summary["pictures"]["count"], 2);
    assert_eq!(
        summary["pictures"]["bytes"].as_u64().expect("bytes"),
        (jpeg_full.len() + jpeg_clean.len()) as u64
    );
    assert_eq!(summary["files"]["count"], 2);

    // The timeline: both pictures, nothing skipped-in.
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 2);
    let paths: Vec<&str> = photos["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert!(paths.contains(&"trip/first.jpg"), "timeline: {paths:?}");
    assert!(paths.contains(&"plain.jpg"));

    // Upload a JPEG with EXIF: stripped at the door, and the
    // bytes on disk — and on the bytes road — are the clean ones.
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=gate.jpg",
        jpeg_full.clone(),
    )
    .await;
    assert_eq!(status, 200, "upload: {answer}");
    assert_eq!(answer["stripped"], "yes");
    assert_eq!(
        answer["size"].as_u64().expect("size"),
        jpeg_clean.len() as u64
    );
    let landed = answer["path"].as_str().expect("path").to_string();
    assert!(
        landed.starts_with("Inbox/") && landed.ends_with("/gate.jpg"),
        "{landed}"
    );
    assert_eq!(
        std::fs::read(pictures.join(&landed)).expect("landed"),
        jpeg_clean
    );

    // The bytes road serves the stripped bytes whole…
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=pictures&path={landed}"
        ))
        .bearer_auth(knight)
        .send()
        .await
        .expect("bytes");
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .expect("ct")
            .to_str()
            .unwrap(),
        "image/jpeg"
    );
    let whole = response.bytes().await.expect("whole").to_vec();
    assert_eq!(whole, jpeg_clean);

    // …and by Range: 206, Content-Range, the exact slice.
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=pictures&path={landed}"
        ))
        .bearer_auth(knight)
        .header("Range", "bytes=2-5")
        .send()
        .await
        .expect("range");
    assert_eq!(response.status().as_u16(), 206);
    assert_eq!(
        response
            .headers()
            .get("content-range")
            .expect("cr")
            .to_str()
            .unwrap(),
        format!("bytes 2-5/{}", jpeg_clean.len())
    );
    let slice = response.bytes().await.expect("slice").to_vec();
    assert_eq!(slice, jpeg_clean[2..=5].to_vec());

    // A range past the end is a 416.
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=pictures&path={landed}"
        ))
        .bearer_auth(knight)
        .header("Range", "bytes=99999-")
        .send()
        .await
        .expect("bad range");
    assert_eq!(response.status().as_u16(), 416);

    // A PNG's text chunk is stripped too; a plain JPEG reports
    // no-metadata; a non-picture says not-applicable.
    let (png_full, png_clean) = png_with_text();
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=shot.png",
        png_full,
    )
    .await;
    assert_eq!(status, 200, "png upload: {answer}");
    assert_eq!(answer["stripped"], "yes");
    assert_eq!(
        std::fs::read(pictures.join(answer["path"].as_str().expect("path"))).expect("png"),
        png_clean
    );
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=clean.jpg",
        jpeg_clean.clone(),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["stripped"], "no-metadata");
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=notes.txt",
        b"just words".to_vec(),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["stripped"], "not-applicable");

    // A collision earns (2) and never overwrites.
    let (status, second) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=gate.jpg",
        jpeg_clean.clone(),
    )
    .await;
    assert_eq!(status, 200);
    let second_path = second["path"].as_str().expect("path").to_string();
    assert!(second_path.ends_with("/gate (2).jpg"), "{second_path}");
    assert_eq!(second["stripped"], "no-metadata");

    // A malformed strippable image is refused whole and never
    // appears in the library.
    let bad = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x28, b'E', b'x'];
    let (status, refusal) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=broken.jpg",
        bad,
    )
    .await;
    assert_eq!(status, 400, "malformed: {refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("words")
            .contains("not whole")
    );
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos?q=broken",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 0);

    // A path that steps outside the root is refused.
    let (status, refusal) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/bytes?shelf=files&path=../core.json",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 400, "traversal: {refusal}");
    assert!(refusal["error"].is_string());

    // The files tree: folders first, then the folder's own files.
    let (status, listing) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/files",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "files: {listing}");
    let items = listing["items"].as_array().expect("items");
    assert_eq!(items[0]["name"], "sub");
    assert_eq!(items[0]["folder"], true);
    assert_eq!(items[0]["size"], 1, "a folder's size is its file count");
    assert!(items.iter().any(|item| item["path"] == "note.txt"));
    let (status, listing) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/files?folder=sub",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(listing["total"], 1);
    assert_eq!(listing["items"][0]["path"], "sub/nested.txt");
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/files?folder=nowhere",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 400, "a folder that does not stand is refused");

    // The recordings lift's road: a named folder inside the root.
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=files&name=show.ts&folder=Recordings",
        ts_fixture(),
    )
    .await;
    assert_eq!(status, 200, "lift: {answer}");
    assert_eq!(answer["path"], "Recordings/show.ts");
    assert_eq!(answer["stripped"], "not-applicable");
    assert_eq!(
        std::fs::read(files.join("Recordings/show.ts")).expect("lifted"),
        ts_fixture()
    );

    // Labels ride the entries and feed the search.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/label",
        Some(knight),
        Some(json!({
            "shelf": "pictures",
            "path": "plain.jpg",
            "labels": ["beach", "scarlett"],
        })),
    )
    .await;
    assert_eq!(status, 200, "label: {answer}");
    assert_eq!(answer["labels"], json!(["beach", "scarlett"]));
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos?q=BEACH",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 1);
    assert_eq!(photos["items"][0]["path"], "plain.jpg");
    assert_eq!(photos["items"][0]["labels"], json!(["beach", "scarlett"]));

    // Albums: make, gather, read through the album, let go, drop.
    let (status, album) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/albums",
        Some(knight),
        Some(json!({ "name": "The Trip" })),
    )
    .await;
    assert_eq!(status, 200, "album: {album}");
    let album_id = album["id"].as_str().expect("album id").to_string();
    assert_eq!(album["name"], "The Trip");
    assert_eq!(album["paths"], json!([]));
    let (status, album) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/albums/{album_id}/add"),
        Some(knight),
        Some(json!({ "path": "trip/first.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "add: {album}");
    assert_eq!(album["paths"], json!(["trip/first.jpg"]));
    let (status, photos) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/library/photos?album={album_id}"),
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 1);
    assert_eq!(photos["items"][0]["path"], "trip/first.jpg");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/albums/no-such-album/add",
        Some(knight),
        Some(json!({ "path": "trip/first.jpg" })),
    )
    .await;
    assert_eq!(status, 400, "an unknown album is refused");
    let (status, album) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/albums/{album_id}/remove"),
        Some(knight),
        Some(json!({ "path": "trip/first.jpg" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(album["paths"], json!([]));
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/albums/{album_id}/drop"),
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "drop: {answer}");
    let (status, albums) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/albums",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(albums["albums"], json!([]));

    // A file dropped into the root by the sync itself appears
    // after a rescan.
    write(&pictures.join("synced-later.jpg"), &jpeg_clean);
    let (status, summary) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/rescan",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos?q=synced-later",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 1);
    let _ = summary;
}

#[tokio::test]
async fn unlit_shelves_answer_honestly_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({ "backup_member_name": "knight" })).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let knight = knight.as_str();

    let (status, summary) = call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
    assert_eq!(status, 200, "summary: {summary}");
    assert_eq!(summary["pictures"], json!({ "lit": false }));
    assert_eq!(summary["files"], json!({ "lit": false }));

    for (method, path, body) in [
        ("GET", "/api/v1/library/photos", None),
        ("GET", "/api/v1/library/files", None),
        (
            "GET",
            "/api/v1/library/bytes?shelf=pictures&path=x.jpg",
            None,
        ),
    ] {
        let (status, refusal) = call(&client, base, method, path, Some(knight), body).await;
        assert_eq!(status, 400, "unlit {path}: {refusal}");
        assert_eq!(
            refusal["error"], "This shelf is not set on this house yet.",
            "unlit {path} speaks the plain sentence"
        );
    }
    let (status, refusal) = upload(
        &client,
        base,
        Some(knight),
        "shelf=files&name=x.txt",
        b"data".to_vec(),
    )
    .await;
    assert_eq!(status, 400, "unlit upload: {refusal}");
    assert_eq!(refusal["error"], "This shelf is not set on this house yet.");
}

// ----- the music shelf + the sweep, on the wire -----

#[tokio::test]
async fn music_shelf_and_disk_arrivals_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let music = dir.path().join("music");
    std::fs::create_dir_all(music.join("artist")).expect("music tree");
    write(&music.join("artist/song.wma"), b"wma-track-bytes");
    write(&music.join("plain.mp3"), b"mp3-bytes");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let knight = knight.as_str();
    let core = spawn_core(
        dir.path(),
        json!({
            "library_music_dir": music.to_string_lossy(),
            "backup_member_name": "knight",
        }),
    )
    .await;
    let base = &core.url;
    let client = reqwest::Client::new();

    // The summary carries the third shelf; the two older keys
    // stand exactly as the existing faces read them.
    let (status, summary) = call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
    assert_eq!(status, 200, "summary: {summary}");
    assert_eq!(summary["music"]["lit"], true);
    assert_eq!(summary["music"]["count"], 2);
    assert_eq!(summary["pictures"], json!({ "lit": false }));
    assert_eq!(summary["files"], json!({ "lit": false }));

    // The music road walks folders in the files shelf's shape,
    // and the wma stands as kind audio.
    let (status, listing) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/music?folder=artist",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "music listing: {listing}");
    assert_eq!(listing["total"], 1);
    assert_eq!(listing["items"][0]["path"], "artist/song.wma");
    assert_eq!(listing["items"][0]["kind"], "audio");

    // The bytes road serves the wma with its own MIME, by Range.
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=music&path=artist/song.wma"
        ))
        .bearer_auth(knight)
        .header("Range", "bytes=0-3")
        .send()
        .await
        .expect("wma bytes");
    assert_eq!(response.status().as_u16(), 206);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .expect("ct")
            .to_str()
            .unwrap(),
        "audio/x-ms-wma"
    );
    assert_eq!(
        response.bytes().await.expect("slice").to_vec(),
        b"wma-".to_vec()
    );

    // A track dropped onto disk alone — the sync's delivery —
    // appears with NO rescan call, on the sweep's minute.
    write(&music.join("delivered.flac"), b"flac-bytes");
    let deadline = std::time::Instant::now() + Duration::from_secs(90);
    loop {
        let (status, summary) =
            call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
        assert_eq!(status, 200);
        if summary["music"]["count"] == 3 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the disk arrival never appeared on its own: {summary}"
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

// ----- the owner gate (security audit F1, 2026-12-01) -----

#[tokio::test]
async fn library_belongs_to_the_owner_alone_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);

    let pictures: PathBuf = dir.path().join("pics");
    let (jpeg_full, jpeg_clean) = jpeg_with_exif();
    write(&pictures.join("plain.jpg"), &jpeg_clean);
    let _ = jpeg_full;

    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "backup_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let knight = knight.as_str();
    let dame = dame.as_str();

    // The owner keeps the whole Library: summary, list,
    // upload, and the bytes back down.
    let (status, summary) = call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
    assert_eq!(status, 200, "owner summary: {summary}");
    assert_eq!(summary["pictures"]["count"], 1);
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "owner list: {photos}");
    assert_eq!(photos["total"], 1);
    let (status, answer) = upload(
        &client,
        base,
        Some(knight),
        "shelf=pictures&name=gate.jpg",
        jpeg_clean.clone(),
    )
    .await;
    assert_eq!(status, 200, "owner upload: {answer}");
    let (status, served) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/bytes?shelf=pictures&path=plain.jpg",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "owner download answers: {served}");
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=pictures&path=plain.jpg"
        ))
        .bearer_auth(knight)
        .send()
        .await
        .expect("owner bytes");
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(response.bytes().await.expect("whole").to_vec(), jpeg_clean);

    // The second activated member is refused on every shelf
    // road — list, download, upload, and the rest — in the
    // one plain sentence, never a leak of the shelves' shape.
    for (method, path, body) in [
        ("GET", "/api/v1/library", None),
        ("GET", "/api/v1/library/photos", None),
        ("GET", "/api/v1/library/files", None),
        ("GET", "/api/v1/library/music", None),
        (
            "GET",
            "/api/v1/library/bytes?shelf=pictures&path=plain.jpg",
            None,
        ),
        ("POST", "/api/v1/library/rescan", None),
        ("GET", "/api/v1/library/albums", None),
        (
            "POST",
            "/api/v1/library/albums",
            Some(json!({ "name": "x" })),
        ),
        (
            "POST",
            "/api/v1/library/label",
            Some(json!({ "shelf": "pictures", "path": "plain.jpg", "labels": [] })),
        ),
        ("GET", "/api/v1/library/versions?path=plain.jpg", None),
        (
            "POST",
            "/api/v1/library/versions",
            Some(json!({ "path": "plain.jpg", "note": "hers" })),
        ),
    ] {
        let (status, refusal) = call(&client, base, method, path, Some(dame), body).await;
        assert_eq!(status, 403, "non-owner {method} {path}: {refusal}");
        assert_eq!(
            refusal["error"], LIBRARY_OWNER_WORDS,
            "non-owner {method} {path} speaks the plain sentence"
        );
    }
    let (status, refusal) = upload(
        &client,
        base,
        Some(dame),
        "shelf=pictures&name=hers.jpg",
        jpeg_clean.clone(),
    )
    .await;
    assert_eq!(status, 403, "non-owner upload: {refusal}");
    assert_eq!(refusal["error"], LIBRARY_OWNER_WORDS);
    // And nothing she tried to place ever landed.
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos?q=hers",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(photos["total"], 0);

    // Anonymous is still 401, exactly as before the gate.
    for (method, path, body) in [
        ("GET", "/api/v1/library", None),
        ("GET", "/api/v1/library/photos", None),
        (
            "GET",
            "/api/v1/library/bytes?shelf=pictures&path=plain.jpg",
            None,
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "tokenless {method} {path}");
    }
    let (status, _) = upload(&client, base, None, "shelf=pictures&name=x.jpg", vec![1]).await;
    assert_eq!(status, 401, "tokenless upload");
}
