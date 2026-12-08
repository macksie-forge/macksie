//! RUN #6 LANE E HARDENING: adversarial pass over lane A's
//! Forge git-token repo scoping and the Harp podcast-creation
//! roads lane B's Android app now drives (POST /api/v1/harp/
//! my-shows, .../episodes, Vault POST /api/v1/files).
//!
//! Pins, over real HTTP:
//! - scope matching is case-insensitive in both directions and
//!   a sibling repo under any case-spelling refuses byte-
//!   identically to a token that does not exist, Basic + Bearer;
//! - a scope list longer than the most repos a member can own
//!   is refused at mint (it can never name that many own repos);
//! - a scoped token dies with its repo: after deletion the
//!   transport answers the repo roads' standing 404, and a
//!   scope entry spelled like another member's repo (any case)
//!   still mints nothing;
//! - a git token opens no general API road;
//! - Harp creation: an episode cannot be added to a show whose
//!   creator is a different identity (a foreign show resting in
//!   the store answers the same 404 as a missing one), a
//!   non-audio Vault file cannot become an episode, artwork
//!   must be one of the member's own image files, and the
//!   stated size bounds hold at their exact edges — show
//!   description 4000 bytes, episode description 4000 bytes,
//!   at most 10 categories, each category at most 100 bytes.

mod common;

use base64::Engine;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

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

fn seed_member(dir: &Path, name: &str, founding: bool, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    if founding {
        store.mark_founding(name, now).expect("mark founding");
    }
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
    let url = format!("{base}{path}");
    let mut request = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        "DELETE" => client.delete(url),
        other => panic!("method {other}"),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("response text");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn create_repo(client: &reqwest::Client, base: &str, session: &str, name: &str) {
    let (status, body) = call(
        client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(session),
        Some(json!({ "name": name, "visibility": "private" })),
    )
    .await;
    assert_eq!(status, 200, "create repo {name}: {body}");
}

async fn refs(
    client: &reqwest::Client,
    base: &str,
    owner: &str,
    repo: &str,
    token: &str,
    bearer: bool,
) -> (u16, String) {
    let path = format!("/api/v1/forge/git/{owner}/{repo}.git/info/refs?service=git-upload-pack");
    let request = client.get(format!("{base}{path}"));
    let request = if bearer {
        request.bearer_auth(token)
    } else {
        request.basic_auth(owner, Some(token))
    };
    let response = request.send().await.expect("info/refs reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("info/refs body");
    (status, text)
}

#[tokio::test]
async fn scoped_token_case_tricks_and_oversized_scope_list() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = core.url.clone();
    let client = reqwest::Client::new();

    create_repo(&client, &base, &knight, "alpha").await;
    create_repo(&client, &base, &knight, "beta").await;
    create_repo(&client, &base, &dame, "Gamma").await;

    // Another member's repo name refuses in any case-spelling,
    // with the standing no-oracle sentence.
    for foreign in ["GAMMA", "gAmMa"] {
        let (status, body) = call(
            &client,
            &base,
            "POST",
            "/api/v1/forge/git-tokens",
            Some(&knight),
            Some(json!({ "label": "bad", "repos": [foreign] })),
        )
        .await;
        assert_eq!(status, 404, "scope to foreign {foreign}: {body}");
        assert_eq!(body["error"], "No such repo stands in the Forge.");
    }

    // An oversized scope list — more entries than the most
    // repos a member can ever own — is refused at mint, even
    // when every entry names a real own repo over and over.
    let oversized: Vec<String> = (0..101).map(|_| "alpha".to_string()).collect();
    let (status, body) = call(
        &client,
        &base,
        "POST",
        "/api/v1/forge/git-tokens",
        Some(&knight),
        Some(json!({ "label": "fat", "repos": oversized })),
    )
    .await;
    assert_eq!(status, 400, "oversized scope list refuses: {body}");

    // Mint with the scope spelled in a different case than the
    // repo's standing name; the stored scope is the standing
    // name, and the token opens the repo under any spelling.
    let (status, minted) = call(
        &client,
        &base,
        "POST",
        "/api/v1/forge/git-tokens",
        Some(&knight),
        Some(json!({ "label": "ci", "repos": ["ALPHA"] })),
    )
    .await;
    assert_eq!(status, 200, "case-spelled scope mints: {minted}");
    assert_eq!(minted["repos"], json!(["alpha"]));
    let plain = minted["token"].as_str().expect("plain token").to_string();

    for spelling in ["alpha", "Alpha", "ALPHA"] {
        for bearer in [false, true] {
            let (status, _) = refs(&client, &base, "knight", spelling, &plain, bearer).await;
            assert_eq!(status, 200, "scoped token on {spelling} (bearer={bearer})");
        }
    }

    // The sibling repo refuses under every spelling, byte-
    // identically to a token that does not exist.
    let (bad_status, bad_body) = refs(
        &client,
        &base,
        "knight",
        "beta",
        "mgt_does_not_exist",
        false,
    )
    .await;
    assert_eq!(bad_status, 401);
    for spelling in ["beta", "Beta", "BETA"] {
        for bearer in [false, true] {
            let (status, body) = refs(&client, &base, "knight", spelling, &plain, bearer).await;
            assert_eq!(status, bad_status, "scoped token on sibling {spelling}");
            assert_eq!(body, bad_body, "refusal is byte-identical for {spelling}");
        }
    }

    // A doubled .git suffix does not smuggle the scoped name
    // past the check either.
    let response = client
        .get(format!(
            "{base}/api/v1/forge/git/knight/alpha.git.git/info/refs?service=git-upload-pack"
        ))
        .basic_auth("knight", Some(&plain))
        .send()
        .await
        .expect("info/refs reaches the Core");
    assert_eq!(
        response.status().as_u16(),
        401,
        "doubled .git suffix refuses"
    );

    // The scoped token opens no general API road.
    let (status, _) = call(
        &client,
        &base,
        "GET",
        "/api/v1/forge/repos",
        Some(&plain),
        None,
    )
    .await;
    assert_eq!(status, 401, "git token on the session repos road");

    // Deleting the scoped repo retires the token's reach with
    // it: the transport now answers the repo roads' 404.
    let (status, body) = call(
        &client,
        &base,
        "DELETE",
        "/api/v1/forge/repos/knight/alpha",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "delete alpha: {body}");
    let (status, _) = refs(&client, &base, "knight", "alpha", &plain, false).await;
    assert_eq!(status, 404, "scoped token on its deleted repo");
}

// -- Harp creation roads -------------------------------------------------

async fn node_call(
    client: &reqwest::Client,
    core: &common::TestCore,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let token = core.token();
    let url = format!("{}{path}", core.url);
    let mut request = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        other => panic!("method {other}"),
    }
    .bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("response text");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn upload(
    client: &reqwest::Client,
    core: &common::TestCore,
    name: &str,
    content_type: &str,
    bytes: &[u8],
) -> String {
    let (status, body) = node_call(
        client,
        core,
        "POST",
        "/api/v1/files",
        Some(json!({
            "file_name": name,
            "content_type": content_type,
            "visibility": "private",
            "content_base64": base64::engine::general_purpose::STANDARD.encode(bytes),
        })),
    )
    .await;
    assert_eq!(status, 200, "upload {name}: {body}");
    body["file_id"].as_str().expect("file id").to_string()
}

async fn create_show(
    client: &reqwest::Client,
    core: &common::TestCore,
    extra: Value,
) -> (u16, Value) {
    let mut body = json!({
        "title": "Lane E Show",
        "description": "A show made in the lab.",
        "author": "Knight",
    });
    if let Value::Object(map) = extra {
        for (key, value) in map {
            body[key] = value;
        }
    }
    node_call(client, core, "POST", "/api/v1/harp/my-shows", Some(body)).await
}

#[tokio::test]
async fn harp_creation_abuse_and_bounds() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let audio_id = upload(
        &client,
        &core,
        "ep1.mp3",
        "audio/mpeg",
        b"ID3\x04\x00\x00\x00\x00\x00\x00\x00fake mp3 bytes",
    )
    .await;
    let text_id = upload(&client, &core, "notes.txt", "text/plain", b"not audio").await;
    let image_id = upload(&client, &core, "cover.png", "image/png", b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00IEND\xaeB\x60\x82").await;

    // Artwork must be an image file from the member's own
    // Vault: a text file and an unknown id both refuse.
    let (status, _) = create_show(&client, &core, json!({ "artwork_file_id": text_id })).await;
    assert_eq!(status, 400, "text file as artwork refuses");
    let (status, _) =
        create_show(&client, &core, json!({ "artwork_file_id": "no-such-file" })).await;
    assert_eq!(status, 400, "unknown artwork id refuses");

    // Category bounds: 11 categories refuse, and a single
    // category over 100 bytes refuses.
    let many: Vec<String> = (0..11).map(|i| format!("cat{i}")).collect();
    let (status, _) = create_show(&client, &core, json!({ "categories": many })).await;
    assert_eq!(status, 400, "11 categories refuse");
    let (status, _) = create_show(&client, &core, json!({ "categories": ["x".repeat(101)] })).await;
    assert_eq!(status, 400, "a 101-byte category refuses");

    // Show description boundary: 4000 bytes stands, 4001 refuses.
    let (status, _) = create_show(&client, &core, json!({ "description": "d".repeat(4001) })).await;
    assert_eq!(status, 400, "4001-byte show description refuses");

    let (status, show) = create_show(
        &client,
        &core,
        json!({
            "description": "d".repeat(4000),
            "categories": ["Technology", "Comedy"],
            "artwork_file_id": image_id,
        }),
    )
    .await;
    assert_eq!(status, 200, "show at the bounds stands: {show}");
    let show_id = show["show_id"].as_str().expect("show id").to_string();

    let episodes_path = format!("/api/v1/harp/my-shows/{show_id}/episodes");
    let add_episode = |audio: String, description: String| {
        let client = &client;
        let core = &core;
        let path = episodes_path.clone();
        async move {
            node_call(
                client,
                core,
                "POST",
                &path,
                Some(json!({
                    "title": "Episode One",
                    "description": description,
                    "audio_file_id": audio,
                    "duration_seconds": 60,
                })),
            )
            .await
        }
    };

    // A non-audio Vault file cannot become an episode, and an
    // unknown file id refuses too.
    let (status, _) = add_episode(text_id.clone(), String::new()).await;
    assert_eq!(status, 400, "text file as episode audio refuses");
    let (status, _) = add_episode("no-such-file".to_string(), String::new()).await;
    assert_eq!(status, 400, "unknown audio id refuses");

    // Episode description boundary: 4001 bytes refuses.
    let (status, _) = add_episode(audio_id.clone(), "e".repeat(4001)).await;
    assert_eq!(status, 400, "4001-byte episode description refuses");

    // The honest episode stands, and its audio is served back
    // through the show's public episode-audio road.
    let (status, episode) = add_episode(audio_id.clone(), "e".repeat(4000)).await;
    assert_eq!(status, 200, "episode at the bounds stands: {episode}");
    let episode_id = episode["episode_id"]
        .as_str()
        .expect("episode id")
        .to_string();

    let token = core.token();
    let response = client
        .get(format!(
            "{}/api/v1/harp/shows/{show_id}/episodes/{episode_id}/audio",
            core.url
        ))
        .bearer_auth(&token)
        .send()
        .await
        .expect("episode audio reaches the Core");
    assert_eq!(response.status().as_u16(), 200, "episode audio serves");
    let bytes = response.bytes().await.expect("audio bytes");
    assert_eq!(
        &bytes[..],
        b"ID3\x04\x00\x00\x00\x00\x00\x00\x00fake mp3 bytes"
    );

    // An episode id that was never made answers 404, and an
    // episode cannot be added to a show that does not exist.
    let response = client
        .get(format!(
            "{}/api/v1/harp/shows/{show_id}/episodes/no-such-episode/audio",
            core.url
        ))
        .bearer_auth(&token)
        .send()
        .await
        .expect("ghost episode reaches the Core");
    assert_eq!(response.status().as_u16(), 404, "ghost episode 404s");
    let (status, _) = node_call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/my-shows/no-such-show/episodes",
        Some(json!({ "title": "X", "audio_file_id": audio_id })),
    )
    .await;
    assert_eq!(status, 404, "episode into a missing show 404s");
}

#[tokio::test]
async fn episode_into_another_members_show_refuses_like_a_missing_show() {
    // A show whose creator is a different identity, resting in
    // the store the way a federated or migrated catalog could
    // hold one. Adding an episode to it must answer the same
    // 404 as a show that does not exist, and it must not appear
    // in this member's own show list.
    let dir = TempDir::new().expect("temp state dir");
    let foreign_show = json!({
        "protocol_version": 1,
        "show_id": "foreign-show-1",
        "title": "Someone Else's Show",
        "description": "Not made here.",
        "author": "Dame",
        "language": "en",
        "categories": [],
        "artwork_file_id": null,
        "creator_identity": "dame.somewhere-else",
        "created_at_unix": 1,
        "signature": "",
    });
    std::fs::write(
        dir.path().join("harp_podcasts.json"),
        serde_json::to_vec(&json!({
            "created_shows": [foreign_show],
            "created_episodes": [],
        }))
        .expect("seed json"),
    )
    .expect("seed harp podcasts");

    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let audio_id = upload(
        &client,
        &core,
        "ep.mp3",
        "audio/mpeg",
        b"ID3\x04\x00\x00\x00\x00\x00\x00\x00fake mp3 bytes",
    )
    .await;

    let (status, body) = node_call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/my-shows/foreign-show-1/episodes",
        Some(json!({ "title": "Sneak", "audio_file_id": audio_id })),
    )
    .await;
    assert_eq!(status, 404, "episode into a foreign show: {body}");
    assert_eq!(body["error"], "Show not found");

    let (status, shows) = node_call(&client, &core, "GET", "/api/v1/harp/my-shows", None).await;
    assert_eq!(status, 200);
    let shows = shows.as_array().expect("show list");
    assert!(
        shows.is_empty(),
        "the foreign show is not listed as mine: {shows:?}"
    );
}
