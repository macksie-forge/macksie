//! THE FORGE GIT TOKENS over HTTP (run 4, lane 1): a member
//! mints a dedicated git token through the session road, the
//! real git client clones and pushes with it (Basic auth,
//! member name + git token), the token opens no general API
//! road, another member cannot spend or revoke it, and
//! revoking it stops the git transport at once. The session
//! token keeps working for git throughout. Lab accounts only;
//! temp state only.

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

fn git(args: &[&str], cwd: &Path) {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test]
async fn git_tokens_open_git_transport_and_nothing_else() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight_session = seed_member(dir.path(), "knight", true, now);
    let dame_session = seed_member(dir.path(), "dame-lab", false, now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let api = |path: &str| format!("{}{path}", core.url);

    // The owner founds a public repo through the face road.
    let created = client
        .post(api("/api/v1/forge/repos"))
        .bearer_auth(&knight_session)
        .json(&json!({ "name": "demo", "description": "token road demo", "visibility": "public" }))
        .send()
        .await
        .expect("create repo");
    assert_eq!(created.status(), StatusCode::OK);
    let repo: Value = created.json().await.expect("repo json");
    assert_eq!(repo["clone_path"], "/api/v1/forge/git/knight/demo.git");

    // Mint a git token: the plain token comes back exactly
    // once, and the list road never shows it again.
    let minted = client
        .post(api("/api/v1/forge/git-tokens"))
        .bearer_auth(&knight_session)
        .json(&json!({ "label": "laptop git" }))
        .send()
        .await
        .expect("mint git token");
    assert_eq!(minted.status(), StatusCode::OK);
    let minted: Value = minted.json().await.expect("minted json");
    let git_token = minted["token"]
        .as_str()
        .expect("plain token once")
        .to_string();
    assert!(
        git_token.starts_with("mgt_"),
        "git token carries its prefix"
    );
    let token_id = minted["id"].as_str().expect("token id").to_string();
    assert!(
        minted.get("token_hash").is_none(),
        "the hash never leaves the store"
    );

    let listed = client
        .get(api("/api/v1/forge/git-tokens"))
        .bearer_auth(&knight_session)
        .send()
        .await
        .expect("list git tokens");
    assert_eq!(listed.status(), StatusCode::OK);
    let listed_text = listed.text().await.expect("list text");
    assert!(listed_text.contains("laptop git"));
    assert!(
        !listed_text.contains(&git_token),
        "the plain token is never listed"
    );

    // A git token is NOT a session: it opens no general API
    // road, not even the Forge face or its own management road.
    for path in [
        "/api/v1/forge/repos",
        "/api/v1/forge/git-tokens",
        "/api/v1/planner/lists",
    ] {
        let refused = client
            .get(api(path))
            .bearer_auth(&git_token)
            .send()
            .await
            .expect("git token on a general road");
        assert_eq!(
            refused.status(),
            StatusCode::UNAUTHORIZED,
            "a git token must not authenticate {path}"
        );
    }

    // The git transport accepts the git token (Basic, member
    // name + token) — and refuses it under another member's
    // name.
    let info_refs = |user: &str, password: &str| {
        client
            .get(api(
                "/api/v1/forge/git/knight/demo.git/info/refs?service=git-upload-pack",
            ))
            .basic_auth(user, Some(password))
    };
    let ok = info_refs("knight", &git_token)
        .send()
        .await
        .expect("info/refs with git token");
    assert_eq!(ok.status(), StatusCode::OK);
    let wrong_name = info_refs("dame-lab", &git_token)
        .send()
        .await
        .expect("info/refs under another name");
    assert_eq!(wrong_name.status(), StatusCode::UNAUTHORIZED);

    // The session token still works for git, as before.
    let session_ok = info_refs("knight", &knight_session)
        .send()
        .await
        .expect("info/refs with session token");
    assert_eq!(session_ok.status(), StatusCode::OK);

    // End to end with the real git client: clone, commit, push
    // with the git token, then clone again and see the file.
    // The git client is blocking process IO, so it runs on the
    // blocking pool — the runtime thread that serves the Core
    // must stay free to answer it.
    let clone_url = format!(
        "http://knight:{}@{}/api/v1/forge/git/knight/demo.git",
        git_token,
        core.url.strip_prefix("http://").expect("loopback url")
    );
    let cloned = tokio::task::spawn_blocking(move || {
        let scratch = TempDir::new().expect("scratch dir");
        let work = scratch.path().join("work");
        git(
            &["clone", "--quiet", &clone_url, work.to_str().unwrap()],
            scratch.path(),
        );
        std::fs::write(work.join("hello.txt"), "from a git token\n").expect("write file");
        git(&["add", "."], &work);
        git(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab",
                "commit",
                "--quiet",
                "-m",
                "hello",
            ],
            &work,
        );
        git(&["push", "--quiet", "origin", "HEAD:main"], &work);
        let verify = scratch.path().join("verify");
        git(
            &["clone", "--quiet", &clone_url, verify.to_str().unwrap()],
            scratch.path(),
        );
        std::fs::read_to_string(verify.join("hello.txt")).expect("cloned file")
    })
    .await
    .expect("git round trip task");
    assert_eq!(cloned, "from a git token\n");

    // Another member cannot revoke the token (the one
    // no-oracle 404), and their own list stays empty.
    let foreign_revoke = client
        .delete(api(&format!("/api/v1/forge/git-tokens/{token_id}")))
        .bearer_auth(&dame_session)
        .send()
        .await
        .expect("foreign revoke");
    assert_eq!(foreign_revoke.status(), StatusCode::NOT_FOUND);
    let dame_list = client
        .get(api("/api/v1/forge/git-tokens"))
        .bearer_auth(&dame_session)
        .send()
        .await
        .expect("dame list");
    let dame_list: Value = dame_list.json().await.expect("dame list json");
    assert_eq!(dame_list["tokens"].as_array().map(Vec::len), Some(0));

    // The owner revokes: the git transport stops at once,
    // while the session token keeps working.
    let revoked = client
        .delete(api(&format!("/api/v1/forge/git-tokens/{token_id}")))
        .bearer_auth(&knight_session)
        .send()
        .await
        .expect("revoke git token");
    assert_eq!(revoked.status(), StatusCode::OK);
    let after_revoke = info_refs("knight", &git_token)
        .send()
        .await
        .expect("info/refs after revoke");
    assert_eq!(after_revoke.status(), StatusCode::UNAUTHORIZED);
    let session_still = info_refs("knight", &knight_session)
        .send()
        .await
        .expect("info/refs with session after revoke");
    assert_eq!(session_still.status(), StatusCode::OK);

    core.stop().await;
}
