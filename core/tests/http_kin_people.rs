//! HTTP integration tests for the Kin picker road (founder fix
//! 2026-12-01): GET /api/v1/kin/people lists ONLY the people known
//! to this node — the accounts on this Core (the invite tree rides
//! along as `invited_by`) and the counterparties already standing
//! in its Kin world — in plain name order, so the desktop's Kin face
//! can offer people to tap instead of a blank identity field. There
//! is no discovery here: a name that is neither an account on this
//! Core nor a Kin counterparty never appears.
//!
//! Lab accounts only, seeded through the accounts store directly
//! into a temp state dir, exactly as http_directory.rs seeds.

mod common;

use macksie_core::accounts;
use serde_json::Value;
use tempfile::TempDir;

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) {
    let ticket = store
        .begin_activation(name, code, now)
        .expect("begin activation");
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
    store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
}

fn seed_founder(dir: &std::path::Path, name: &str, now: u64) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now);
}

fn seed_invitee(dir: &std::path::Path, inviter: &str, name: &str, now: u64, activate_them: bool) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    if activate_them {
        activate(&store, name, &invite.code, now);
    }
}

async fn get_json(core: &common::TestCore, path: &str, token: Option<&str>) -> (u16, Value) {
    let mut request = reqwest::Client::new().get(format!("{}{path}", core.url));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("GET");
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    (status, body)
}

async fn post_json(core: &common::TestCore, path: &str, body: Value) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("{}{path}", core.url))
        .bearer_auth(core.token())
        .json(&body)
        .send()
        .await
        .expect("POST");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

fn people_names(body: &Value) -> Vec<String> {
    body["people"]
        .as_array()
        .expect("people array")
        .iter()
        .map(|person| person["name"].as_str().expect("name").to_string())
        .collect()
}

#[tokio::test]
async fn kin_people_lists_node_accounts_invite_tree_and_kin_world() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    seed_founder(dir.path(), "ada", now);
    seed_invitee(dir.path(), "ada", "bob", now, true);
    seed_invitee(dir.path(), "ada", "carol", now, false);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let token = core.token();

    // Anonymous is refused: the picker road is a local, member road.
    let (status, _) = get_json(&core, "/api/v1/kin/people", None).await;
    assert_eq!(status, 401, "anonymous must be refused");

    // The node's own identity names the domain local people live under.
    let (status, identity_body) = get_json(&core, "/api/v1/identity", Some(&token)).await;
    assert_eq!(status, 200);
    let own_identity = identity_body["identity"]
        .as_str()
        .expect("identity")
        .to_string();
    let domain = own_identity.split_once('.').expect("domain").1.to_string();

    let (status, body) = get_json(&core, "/api/v1/kin/people", Some(&token)).await;
    assert_eq!(status, 200, "people road: {body}");
    assert_eq!(
        people_names(&body),
        ["ada", "bob", "carol"],
        "plain name order"
    );
    let people = body["people"].as_array().unwrap();
    let ada = &people[0];
    assert_eq!(ada["identity"], format!("ada.{domain}"));
    assert_eq!(ada["display_name"], "ada");
    assert_eq!(ada["on_this_node"], true);
    assert_eq!(ada["account_state"], "active");
    assert!(ada["invited_by"].is_null());
    assert!(ada["relationship_state"].is_null());
    let bob = &people[1];
    assert_eq!(bob["identity"], format!("bob.{domain}"));
    assert_eq!(bob["invited_by"], "ada", "the invite tree rides along");
    assert_eq!(bob["account_state"], "active");
    let carol = &people[2];
    assert_eq!(carol["account_state"], "pending");
    assert_eq!(carol["invited_by"], "ada");
    // The node's own person never offers themselves.
    assert!(!people.iter().any(|p| p["identity"] == own_identity));

    // A proposal to a picked person — the unchanged propose road,
    // fed the picker's identity instead of a typed one — lands as a
    // pending relationship in this Core's state, and the picker then
    // shows that standing.
    // This bare lab Core has no federation and no mesh, so the
    // unchanged propose road answers 503 "No delivery path" \u2014 but
    // it stores the proposal locally BEFORE delivery is attempted
    // (the standing order in propose_kin_relationship), so the
    // proposal lands as a pending relationship in this Core's state.
    // That landing is what the picker promises; delivery is the
    // outbox's separate, honest story.
    let (status, proposal) = post_json(
        &core,
        "/api/v1/kin/relationships",
        serde_json::json!({
            "recipient_identity": format!("ada.{domain}"),
            "proposer_label": "friend",
        }),
    )
    .await;
    assert_eq!(status, 503, "propose to a picked person: {proposal}");
    assert!(
        proposal["error"]
            .as_str()
            .unwrap()
            .contains("No delivery path")
    );
    let (status, relationships) = get_json(&core, "/api/v1/kin/relationships", Some(&token)).await;
    assert_eq!(status, 200);
    let relationships = relationships.as_array().expect("relationships array");
    assert_eq!(relationships.len(), 1);
    assert_eq!(
        relationships[0]["party_b_identity"],
        format!("ada.{domain}")
    );
    assert_eq!(relationships[0]["state"], "Proposed");

    // A Kin-world counterparty with no account here is listed too,
    // marked as not on this node.
    let (status, _) = post_json(
        &core,
        "/api/v1/kin/relationships",
        serde_json::json!({
            "recipient_identity": "zoe.macksie.example",
            "proposer_label": "friend",
        }),
    )
    .await;
    assert_eq!(
        status, 503,
        "no delivery path in the bare lab Core, as above"
    );
    let (status, body) = get_json(&core, "/api/v1/kin/people", Some(&token)).await;
    assert_eq!(status, 200);
    assert_eq!(people_names(&body), ["ada", "bob", "carol", "zoe"]);
    let people = body["people"].as_array().unwrap();
    assert_eq!(people[0]["relationship_state"], "proposed");
    let zoe = &people[3];
    assert_eq!(zoe["identity"], "zoe.macksie.example");
    assert_eq!(zoe["on_this_node"], false);
    assert!(zoe["account_state"].is_null());
    assert_eq!(zoe["relationship_state"], "proposed");

    core.stop().await;
}

#[tokio::test]
async fn kin_people_empty_world_is_an_honest_empty_list() {
    let core = common::TestCore::spawn().await;
    let token = core.token();
    let (status, body) = get_json(&core, "/api/v1/kin/people", Some(&token)).await;
    assert_eq!(status, 200);
    assert_eq!(body["people"].as_array().map(|list| list.len()), Some(0));
    assert!(body["words"].as_str().unwrap().contains("No one else"));
    core.stop().await;
}
