//! FORGE RUN #6 (lane A): per-repo scoping for Forge git
//! tokens, over real HTTP and the real git client.
//!
//! Run #4's tokens were all-or-nothing across a member's
//! repos. These tests pin the new shape: a token minted with
//! a repo list opens only those repos on the git transport
//! (clone and push), fails on any other repo exactly like a
//! token that does not exist, can never be minted against a
//! repo its owner does not own, dies at once when revoked,
//! and still opens no general API road — while an unscoped
//! token behaves exactly as it did in run #4. Lab accounts
//! only; temp state only.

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

async fn mint_scoped(
    client: &reqwest::Client,
    base: &str,
    session: &str,
    label: &str,
    repos: &[&str],
) -> (u16, Value) {
    call(
        client,
        base,
        "POST",
        "/api/v1/forge/git-tokens",
        Some(session),
        Some(json!({ "label": label, "repos": repos })),
    )
    .await
}

fn refs_path(repo: &str, service: &str) -> String {
    format!("/api/v1/forge/git/knight/{repo}.git/info/refs?service={service}")
}

/// The status the transport answers for one Basic-auth
/// info/refs request.
async fn refs_status(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: &str,
) -> (u16, String) {
    let response = client
        .get(format!("{base}{path}"))
        .basic_auth("knight", Some(token))
        .send()
        .await
        .expect("info/refs reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("info/refs body");
    (status, text)
}

/// Clone (and optionally commit + push) with the real git
/// client, spending `token` as the Basic password. Blocking
/// process IO runs on the blocking pool — the runtime thread
/// that serves the Core must stay free to answer it (the
/// run #4 harness shape).
async fn git_round_trip(base: String, repo: String, token: String, push: bool) -> bool {
    tokio::task::spawn_blocking(move || {
        let host = base.strip_prefix("http://").expect("host").to_string();
        let clone_url = format!("http://knight:{token}@{host}/api/v1/forge/git/knight/{repo}.git");
        let scratch = TempDir::new().expect("scratch");
        let work = scratch.path().join("work");
        let run = |args: &[&str], cwd: &Path| -> bool {
            Command::new("git")
                .args(args)
                .current_dir(cwd)
                .env("GIT_TERMINAL_PROMPT", "0")
                .stdin(std::process::Stdio::null())
                .output()
                .map(|output| output.status.success())
                .unwrap_or(false)
        };
        if !run(
            &["clone", "--quiet", &clone_url, work.to_str().unwrap()],
            scratch.path(),
        ) {
            return false;
        }
        if !push {
            return true;
        }
        run(&["config", "user.email", "knight@example.com"], &work)
            && run(&["config", "user.name", "Knight"], &work)
            && std::fs::write(work.join("scoped.txt"), "scoped push\n").is_ok()
            && run(&["add", "."], &work)
            && run(&["commit", "--quiet", "-m", "scoped"], &work)
            && run(&["push", "--quiet", "origin", "HEAD:main"], &work)
    })
    .await
    .expect("git task")
}

#[tokio::test]
async fn scoped_token_opens_only_its_named_repo() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = core.url.clone();
    let client = reqwest::Client::new();

    create_repo(&client, &base, &knight, "alpha").await;
    create_repo(&client, &base, &knight, "beta").await;
    create_repo(&client, &base, &dame, "gamma").await;

    // A token can never be scoped to a repo its owner does not
    // own: another member's repo and a repo that does not
    // exist refuse with the same no-oracle sentence, at the
    // repo roads' standing 404.
    for foreign in ["gamma", "ghost"] {
        let (status, body) = mint_scoped(&client, &base, &knight, "bad scope", &[foreign]).await;
        assert_eq!(status, 404, "scope to {foreign}: {body}");
        assert_eq!(
            body["error"], "No such repo stands in the Forge.",
            "one no-oracle sentence for unowned and unknown repos: {body}"
        );
    }

    // Mint the scoped token; the mint answer and the list both
    // carry the scope, and never the plain token again.
    let (status, minted) = mint_scoped(&client, &base, &knight, "alpha ci", &["alpha"]).await;
    assert_eq!(status, 200, "scoped mint: {minted}");
    assert_eq!(minted["repos"], json!(["alpha"]));
    let plain = minted["token"].as_str().expect("plain token").to_string();

    let (status, listed) = call(
        &client,
        &base,
        "GET",
        "/api/v1/forge/git-tokens",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let tokens = listed["tokens"].as_array().expect("token list");
    assert_eq!(tokens.len(), 1, "the refused mints left nothing behind");
    assert_eq!(tokens[0]["repos"], json!(["alpha"]));

    // On its own repo the scoped token opens both transport
    // services, as Basic and as Bearer.
    for service in ["git-upload-pack", "git-receive-pack"] {
        let (status, _) = refs_status(&client, &base, &refs_path("alpha", service), &plain).await;
        assert_eq!(status, 200, "scoped token on its repo ({service})");
    }
    let response = client
        .get(format!("{base}{}", refs_path("alpha", "git-upload-pack")))
        .bearer_auth(&plain)
        .send()
        .await
        .expect("bearer info/refs");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "scoped token as Bearer on its repo"
    );

    // On the owner's other repo it fails exactly like a token
    // that does not exist: same status, same body, no hint.
    let garbage = "mgt_no_such_token_at_all";
    for service in ["git-upload-pack", "git-receive-pack"] {
        let path = refs_path("beta", service);
        let (scoped_status, scoped_body) = refs_status(&client, &base, &path, &plain).await;
        let (garbage_status, garbage_body) = refs_status(&client, &base, &path, garbage).await;
        assert_eq!(
            scoped_status, 401,
            "scoped token on another repo ({service})"
        );
        assert_eq!(scoped_status, garbage_status, "same status as a bad token");
        assert_eq!(
            scoped_body, garbage_body,
            "same body as a bad token — no leak"
        );
    }

    // The real git client: clone AND push on the scoped repo
    // succeed; a clone of the other repo fails.
    assert!(
        git_round_trip(base.clone(), "alpha".into(), plain.clone(), true).await,
        "scoped token clones and pushes its own repo"
    );
    assert!(
        !git_round_trip(base.clone(), "beta".into(), plain.clone(), false).await,
        "scoped token cannot clone the owner's other repo"
    );

    // And the scoped token still opens no general API road.
    for path in ["/api/v1/forge/repos", "/api/v1/forge/git-tokens"] {
        let (status, _) = call(&client, &base, "GET", path, Some(&plain), None).await;
        assert_eq!(status, 401, "scoped git token on {path} must refuse");
    }
}

#[tokio::test]
async fn scoped_revocation_is_immediate_and_unscoped_tokens_stand_as_before() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", true, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = core.url.clone();
    let client = reqwest::Client::new();

    create_repo(&client, &base, &knight, "alpha").await;
    create_repo(&client, &base, &knight, "beta").await;

    let (status, scoped) = mint_scoped(&client, &base, &knight, "scoped", &["alpha"]).await;
    assert_eq!(status, 200);
    let scoped_id = scoped["id"].as_str().expect("id").to_string();
    let scoped_plain = scoped["token"].as_str().expect("plain").to_string();

    let (status, open) = mint_scoped(&client, &base, &knight, "open", &[]).await;
    assert_eq!(status, 200);
    assert_eq!(
        open["repos"],
        json!([]),
        "an unscoped mint carries no repo list"
    );
    let open_plain = open["token"].as_str().expect("plain").to_string();

    // Unscoped behaves exactly as run #4 left it: both repos
    // open, by advertisement and by a real clone alike.
    for repo in ["alpha", "beta"] {
        let (status, _) = refs_status(
            &client,
            &base,
            &refs_path(repo, "git-upload-pack"),
            &open_plain,
        )
        .await;
        assert_eq!(status, 200, "unscoped token on {repo}");
    }
    assert!(
        git_round_trip(base.clone(), "beta".into(), open_plain.clone(), false).await,
        "unscoped token clones the second repo, as before"
    );

    // The scoped token works, is revoked, and is dead on the
    // very next request — on the repo it was scoped to.
    let (status, _) = refs_status(
        &client,
        &base,
        &refs_path("alpha", "git-upload-pack"),
        &scoped_plain,
    )
    .await;
    assert_eq!(status, 200, "scoped token stands before revocation");
    let (status, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/forge/git-tokens/{scoped_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "revoke the scoped token");
    let (status, _) = refs_status(
        &client,
        &base,
        &refs_path("alpha", "git-upload-pack"),
        &scoped_plain,
    )
    .await;
    assert_eq!(status, 401, "a revoked scoped token is dead at once");
    assert!(
        !git_round_trip(base.clone(), "alpha".into(), scoped_plain.clone(), false).await,
        "no clone with a revoked scoped token"
    );

    // The unscoped token is untouched by the revocation.
    let (status, _) = refs_status(
        &client,
        &base,
        &refs_path("alpha", "git-upload-pack"),
        &open_plain,
    )
    .await;
    assert_eq!(status, 200, "the unscoped token still stands");
}
