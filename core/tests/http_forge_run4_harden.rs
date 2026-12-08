//! FORGE RUN #4 HARDENING (lane/harden-run4): the git-token and
//! repo roads pushed past their stated edges over real HTTP.
//!
//! Pins: the 20-token cap and the 80-letter label cap, cross-
//! member token spend/revoke answering like nothing exists, a
//! git token opening NO general API road (Forge face or any
//! other), revocation stopping the git transport at once, a
//! Basic-auth name/token mismatch refusing, unknown ids at 404,
//! bad bodies at 4xx (never 500), the repo-name/description
//! rules, and the 512 KiB file-read cap against a real pushed
//! file. Lab accounts only; temp state only.

mod common;

use macksie_core::accounts;
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::{
    path::Path,
    process::Command,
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

async fn mint_token(
    client: &reqwest::Client,
    base: &str,
    session: &str,
    label: &str,
) -> (u16, Value) {
    call(
        client,
        base,
        "POST",
        "/api/v1/forge/git-tokens",
        Some(session),
        Some(json!({ "label": label })),
    )
    .await
}

#[tokio::test]
async fn git_token_caps_cross_member_and_general_api_refusals() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = &core.url;
    let client = reqwest::Client::new();

    // Label cap: 80 letters stands, 81 refuses plainly.
    let (status, _) = mint_token(&client, base, &knight, &"l".repeat(80)).await;
    assert_eq!(status, 200, "80-letter label stands");
    let (status, body) = mint_token(&client, base, &knight, &"l".repeat(81)).await;
    assert_eq!(status, 400, "81-letter label refuses: {body}");
    assert!(
        body["error"].as_str().unwrap_or("").contains("80"),
        "{body}"
    );

    // Cap: 20 tokens per member. One is already minted above.
    let mut first_id = String::new();
    let mut first_plain = String::new();
    for i in 0..19 {
        let (status, minted) = mint_token(&client, base, &knight, &format!("token {i}")).await;
        assert_eq!(status, 200, "mint {i}: {minted}");
        if i == 0 {
            first_id = minted["id"].as_str().expect("id").to_string();
            first_plain = minted["token"].as_str().expect("plain token").to_string();
        }
    }
    let (status, body) = mint_token(&client, base, &knight, "one too many").await;
    assert_eq!(status, 400, "the 21st token refuses: {body}");
    assert!(
        body["error"].as_str().unwrap_or("").contains("20"),
        "{body}"
    );

    // Cross-member: dame's list is empty, and revoking knight's
    // token id from dame's session answers the same sentence as
    // an id that does not exist at all (no oracle).
    let (status, listed) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/git-tokens",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(listed["tokens"].as_array().map(Vec::len), Some(0));

    let (status_cross, cross) = call(
        &client,
        base,
        "DELETE",
        &format!("/api/v1/forge/git-tokens/{first_id}"),
        Some(&dame),
        None,
    )
    .await;
    let (status_ghost, ghost) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/forge/git-tokens/00000000-0000-0000-0000-000000000000",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status_cross, 404);
    assert_eq!(status_ghost, 404);
    assert_eq!(
        cross["error"], ghost["error"],
        "one no-oracle sentence for both"
    );

    // Knight's token still stands after dame's revoke attempt.
    let (status, listed) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/git-tokens",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(listed["tokens"].as_array().map(Vec::len), Some(20));

    // A git token opens no general API road: not the Forge face,
    // not the token roads themselves, not another module's road.
    for (method, path) in [
        ("GET", "/api/v1/forge/repos"),
        ("GET", "/api/v1/forge/git-tokens"),
        ("GET", "/api/v1/harp/tracks"),
        ("GET", "/api/v1/ivy/videos"),
    ] {
        let (status, _) = call(&client, base, method, path, Some(&first_plain), None).await;
        assert_eq!(status, 401, "git token on {method} {path} must refuse");
    }

    // The node token is not a member session on the Forge face.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/repos",
        Some(&core.token()),
        None,
    )
    .await;
    assert_eq!(status, 401, "node token is not a Forge session");
}

#[tokio::test]
async fn revoked_and_cross_member_git_tokens_stop_at_the_transport() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = core.url.clone();
    let client = reqwest::Client::new();

    let (status, _) = call(
        &client,
        &base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "vault", "visibility": "public" })),
    )
    .await;
    assert_eq!(status, 200);

    let (status, minted) = mint_token(&client, &base, &knight, "ci").await;
    assert_eq!(status, 200);
    let token_id = minted["id"].as_str().expect("id").to_string();
    let plain = minted["token"].as_str().expect("plain").to_string();

    let refs = "/api/v1/forge/git/knight/vault.git/info/refs?service=git-upload-pack";
    // The token works as Basic (name + token) and as Bearer.
    for request in [
        client
            .get(format!("{base}{refs}"))
            .basic_auth("knight", Some(&plain)),
        client.get(format!("{base}{refs}")).bearer_auth(&plain),
    ] {
        let response = request.send().await.expect("info/refs");
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "token opens the transport"
        );
    }
    // Under someone else's name the same token refuses, and
    // dame's session token under knight's name refuses too.
    let response = client
        .get(format!("{base}{refs}"))
        .basic_auth("dame-lab", Some(&plain))
        .send()
        .await
        .expect("cross-name info/refs");
    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "a token spends only under its owner's name"
    );
    let response = client
        .get(format!("{base}{refs}"))
        .basic_auth("knight", Some(&dame))
        .send()
        .await
        .expect("mismatched session info/refs");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // Revoke: the transport stops honouring the token at once.
    let (status, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/forge/git-tokens/{token_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let response = client
        .get(format!("{base}{refs}"))
        .basic_auth("knight", Some(&plain))
        .send()
        .await
        .expect("revoked info/refs");
    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "a revoked token is dead"
    );

    // And a real git clone with the revoked token fails. The
    // git client is blocking process IO, so it runs on the
    // blocking pool — the runtime thread that serves the Core
    // must stay free to answer it (the lane's own test shape).
    let host = base.strip_prefix("http://").expect("host").to_string();
    let userinfo = format!("{}:{}", "knight", plain);
    let clone_url = format!("http://{userinfo}@{host}/api/v1/forge/git/knight/vault.git");
    let cloned = tokio::task::spawn_blocking(move || {
        let scratch = TempDir::new().expect("scratch");
        Command::new("git")
            .args(["clone", "--quiet", &clone_url, "stolen"])
            .current_dir(scratch.path())
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run git clone")
            .status
            .success()
    })
    .await
    .expect("clone task");
    assert!(!cloned, "clone with a revoked token must fail");
}

#[tokio::test]
async fn repo_roads_not_found_discipline_and_input_rules() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = &core.url;
    let client = reqwest::Client::new();

    // Unknown repos answer 404 on every face road.
    for (method, path) in [
        ("GET", "/api/v1/forge/repos/ghost/nope"),
        ("DELETE", "/api/v1/forge/repos/ghost/nope"),
        ("GET", "/api/v1/forge/repos/ghost/nope/tree"),
        ("GET", "/api/v1/forge/repos/ghost/nope/readme"),
    ] {
        let (status, body) = call(&client, base, method, path, Some(&knight), None).await;
        assert_eq!(status, 404, "{method} {path}: {body}");
    }
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/repos/ghost/nope/file?path=x.txt",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404, "file of an unknown repo");

    // Bad names refuse at 400 with plain words.
    for name in [
        "../evil",
        "a b",
        ".hidden",
        "x.git",
        "a..b",
        "",
        &"n".repeat(65),
    ] {
        let (status, body) = call(
            &client,
            base,
            "POST",
            "/api/v1/forge/repos",
            Some(&knight),
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, 400, "name {name:?}: {body}");
        assert!(body["error"].is_string());
    }

    // Description cap: 500 stands, 501 refuses.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "described", "description": "d".repeat(500) })),
    )
    .await;
    assert_eq!(status, 200, "500-letter description stands");
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "overdescribed", "description": "d".repeat(501) })),
    )
    .await;
    assert_eq!(status, 400, "501-letter description refuses: {body}");

    // Duplicate name (any case) refuses; a private repo is
    // invisible to dame on read and delete alike.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "DESCRIBED" })),
    )
    .await;
    assert_eq!(status, 400, "duplicate name: {body}");
    let (status, body) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/repos/knight/described",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(
        status, 404,
        "private repo is no-oracle to another member: {body}"
    );
    let (status, _) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/forge/repos/knight/described",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 404, "another member cannot delete it");
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/forge/repos/knight/described",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "and it still stands for its owner");

    // Malformed JSON / missing fields / wrong content type /
    // unknown visibility: 4xx, never 500.
    let malformed = client
        .post(format!("{base}/api/v1/forge/repos"))
        .bearer_auth(&knight)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body("{oops")
        .send()
        .await
        .expect("malformed");
    assert!(
        malformed.status().is_client_error(),
        "malformed JSON: {}",
        malformed.status()
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "description": "no name at all" })),
    )
    .await;
    assert!((400..500).contains(&status), "missing name: {status}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "vis", "visibility": "friends-only" })),
    )
    .await;
    assert!((400..500).contains(&status), "unknown visibility: {status}");
}

#[tokio::test]
async fn file_read_cap_and_path_and_ref_discipline() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = core.url.clone();
    let client = reqwest::Client::new();

    let (status, _) = call(
        &client,
        &base,
        "POST",
        "/api/v1/forge/repos",
        Some(&knight),
        Some(json!({ "name": "caps", "visibility": "private" })),
    )
    .await;
    assert_eq!(status, 200);

    // Push a small file and a 600 KiB file with the real git
    // client, spending the session token as the Basic password.
    // Blocking process IO runs on the blocking pool, as above.
    let host = base.strip_prefix("http://").expect("host").to_string();
    let userinfo = format!("{}:{}", "knight", knight);
    let clone_url = format!("http://{userinfo}@{host}/api/v1/forge/git/knight/caps.git");
    tokio::task::spawn_blocking(move || {
        let scratch = TempDir::new().expect("scratch");
        let work = scratch.path().join("work");
        let run = |args: &[&str], cwd: &Path| {
            let output = Command::new("git")
                .args(args)
                .current_dir(cwd)
                .env("GIT_TERMINAL_PROMPT", "0")
                .stdin(std::process::Stdio::null())
                .output()
                .expect("git");
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run(
            &["clone", "--quiet", &clone_url, work.to_str().unwrap()],
            scratch.path(),
        );
        run(&["config", "user.email", "knight@example.com"], &work);
        run(&["config", "user.name", "Knight"], &work);
        std::fs::write(work.join("small.txt"), "small and readable\n").expect("small file");
        std::fs::write(work.join("big.bin"), vec![b'x'; 600 * 1024]).expect("big file");
        run(&["add", "."], &work);
        run(&["commit", "--quiet", "-m", "caps"], &work);
        run(&["push", "--quiet", "origin", "HEAD:main"], &work);
    })
    .await
    .expect("git round trip task");

    // The small file reads; the big one refuses at the cap,
    // in plain words naming the cap.
    let (status, file) = call(
        &client,
        &base,
        "GET",
        "/api/v1/forge/repos/knight/caps/file?path=small.txt",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "small file: {file}");
    assert_eq!(file["text"], "small and readable\n");
    let (status, body) = call(
        &client,
        &base,
        "GET",
        "/api/v1/forge/repos/knight/caps/file?path=big.bin",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 400, "over-cap file refuses: {body}");
    assert!(
        body["error"].as_str().unwrap_or("").contains("524288"),
        "{body}"
    );

    // A missing file is a 400-class plain refusal (the store's
    // one shape for unreadable paths), never a 500.
    let (status, body) = call(
        &client,
        &base,
        "GET",
        "/api/v1/forge/repos/knight/caps/file?path=absent.txt",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 400, "missing file: {body}");

    // Path walking and ref tricks refuse in the 4xx range.
    for query in [
        "path=../secret",
        "path=%2e%2e%2fsecret",
        "path=small.txt&ref=--help",
        "path=small.txt&ref=main~1",
        "path=small.txt&ref=no-such-ref",
    ] {
        let (status, body) = call(
            &client,
            &base,
            "GET",
            &format!("/api/v1/forge/repos/knight/caps/file?{query}"),
            Some(&knight),
            None,
        )
        .await;
        assert!(
            (400..500).contains(&status),
            "query {query} must refuse 4xx, got {status}: {body}"
        );
    }
}
