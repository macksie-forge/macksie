//! Proof over HTTP: the claim loop, the vote that IS a Tally poll
//! (and stays shut until evidence exists), no source no stamp,
//! knight-and-dame-only stamping, reopening with history kept, the
//! Check-this intake and the verdict card back to the Plaza, the
//! Book of Proof, and the claim's discussion on the shared comment
//! substrate. Lab accounts only (temp homes).

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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

async fn spawn_core(dir: &Path) -> RunningCore {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let config = json!({"listen_address":"127.0.0.1","listen_port":port,"lan_enabled":false,"mesh_enabled":false});
    std::fs::write(dir.join("core.json"), config.to_string()).expect("core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(r) = client.get(format!("{}/health", core.url)).send().await
            && r.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store.begin_activation(name, code, now).expect("begin");
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete")
        .access_token
}

fn founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts");
    store.seed_account(name, now).expect("seed");
    store.mark_founding(name, now).expect("founding");
    let code = store.issue_code(name, now).expect("code");
    activate(&store, name, &code, now)
}

fn invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts");
    let invite = store.issue_invite(inviter, name, now).expect("invite");
    activate(&store, name, &invite.code, now)
}

async fn call(
    core: &RunningCore,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let client = reqwest::Client::new();
    let url = format!("{}{path}", core.url);
    let mut request = if method == "POST" {
        client.post(url)
    } else {
        client.get(url)
    };
    request = request.bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("auth token")
        .trim()
        .to_string()
}

fn evidence(kind: &str) -> Value {
    json!({"kind": kind, "url": "https://example.org/record", "note": "The record itself."})
}

#[tokio::test]
async fn the_claim_loop_vote_gate_no_source_no_stamp_and_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let dame = invitee(dir.path(), "knight", "dame", now);
    let page = invitee(dir.path(), "knight", "page", now);
    let core = spawn_core(dir.path()).await;

    let (status, _) = call(&core, "GET", "/api/v1/proof/home", "nope", None).await;
    assert_eq!(status, 401);

    // ASK: born GATHERING, with a Tally poll of four fixed answers.
    let (status, claim) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        &page,
        Some(json!({"text": "Is it true that cats always land on their feet?"})),
    )
    .await;
    assert_eq!(status, 200, "{claim}");
    let id = claim["claim_id"].as_str().unwrap().to_string();
    assert_eq!(claim["status"], "gathering");
    assert!(claim["stamp"].is_null());
    let labels: Vec<&str> = claim["poll"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["True", "False", "Mixed", "Unproven"]);
    assert_eq!(claim["vote_unlocked"], false);
    let poll_id = claim["poll"]["poll_id"].as_str().unwrap().to_string();
    assert_eq!(claim["poll"]["asker"], "proof:house");

    // The vote is shut until evidence exists — on Proof's road AND on Tally's own road.
    let (status, shut) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/vote"),
        &dame,
        Some(json!({"vote": "false"})),
    )
    .await;
    assert_eq!(status, 400, "{shut}");
    let true_id = claim["poll"]["choices"][0]["choice_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{poll_id}/vote"),
        &dame,
        Some(json!({"answer": {"type":"choices","value":[true_id]}})),
    )
    .await;
    assert_eq!(status, 400, "Tally's road is gated too");
    // And no member can reshape or close the house's poll.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{poll_id}/close"),
        &page,
        None,
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{poll_id}/suggest"),
        &dame,
        Some(json!({"label": "Maybe"})),
    )
    .await;
    assert_eq!(status, 400);
    // Members cannot mint a claim poll by hand either.
    let (status, _) = call(
        &core,
        "POST",
        "/api/v1/tally/polls",
        &page,
        Some(json!({
            "question": "x?", "kind": "pick_one", "choices": [{"label": "A"}, {"label": "B"}],
            "attach": {"surface": "proof", "target_id": id}
        })),
    )
    .await;
    assert_eq!(status, 400);

    // NO SOURCE, NO STAMP: a knight with no evidence is refused.
    let (status, refused) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "FALSE", "key_evidence": []})),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert!(refused.to_string().contains("No source, no stamp"));

    // GATHER: labelled evidence, newest first; a bad label is refused.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence"),
        &dame,
        Some(json!({"kind": "rumor", "url": "https://a.b"})),
    )
    .await;
    assert_eq!(status, 400);
    let (status, one) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence"),
        &dame,
        Some(evidence("document")),
    )
    .await;
    assert_eq!(status, 200, "{one}");
    let first = one["evidence"][0]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(one["vote_unlocked"], true);
    let (_, two) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence"),
        &page,
        Some(evidence("photo")),
    )
    .await;
    assert_eq!(two["evidence"][0]["kind_label"], "Photo", "newest first");
    assert_eq!(two["evidence"][1]["evidence_id"], first.as_str());
    // Solid marks count, and never move the list.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence/{first}/solid"),
        &dame,
        Some(json!({"solid": true})),
    )
    .await;
    assert_eq!(status, 400, "not your own");
    let (_, marked) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence/{first}/solid"),
        &page,
        Some(json!({"solid": true})),
    )
    .await;
    assert_eq!(marked["evidence"][1]["solid_count"], 1);
    assert_eq!(
        marked["evidence"][1]["evidence_id"],
        first.as_str(),
        "marks never reorder"
    );

    // VOTE: one member one vote, counted in Tally's own poll.
    let (status, voted) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/vote"),
        &dame,
        Some(json!({"vote": "false"})),
    )
    .await;
    assert_eq!(status, 200, "{voted}");
    let (_, again) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/vote"),
        &dame,
        Some(json!({"vote": "mixed"})),
    )
    .await;
    assert_eq!(again["people"]["voters"], 1);
    assert_eq!(again["people"]["false"], 0);
    assert_eq!(again["people"]["mixed"], 1);
    let (_, tally_side) = call(
        &core,
        "GET",
        &format!("/api/v1/tally/polls/{poll_id}"),
        &page,
        None,
    )
    .await;
    assert_eq!(
        tally_side["counts"]["voters"], 1,
        "the count lives in Tally"
    );
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/vote"),
        &page,
        Some(json!({"vote": "maybe"})),
    )
    .await;
    assert_eq!(status, 400);

    // STAMP: not for a member — even one who sat at the Table by choice.
    let _ = call(
        &core,
        "POST",
        "/api/v1/table/seat",
        &dame,
        Some(json!({"sit": true})),
    )
    .await;
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &dame,
        Some(json!({"verdict": "FALSE", "key_evidence": [first]})),
    )
    .await;
    assert_eq!(status, 403);
    // Key evidence must be on this claim.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "FALSE", "key_evidence": ["nope"]})),
    )
    .await;
    assert_eq!(status, 400);
    let (status, stamped) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "MIXED", "key_evidence": [first], "note": "Mostly."})),
    )
    .await;
    assert_eq!(status, 200, "{stamped}");
    assert_eq!(stamped["status"], "settled");
    assert_eq!(stamped["stamp"]["verdict"], "MIXED");
    assert_eq!(
        stamped["stamp"]["people_at_stamp"]["mixed"], 1,
        "the count is printed beside the stamp"
    );
    // Stamp and live count both stay visible; a second stamp needs a reopening.
    assert_eq!(stamped["people"]["voters"], 1);
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "TRUE", "key_evidence": [first]})),
    )
    .await;
    assert_eq!(status, 409);
    // The Book of Proof holds it, and search finds it.
    let (_, book) = call(&core, "GET", "/api/v1/proof/book?q=cats", &page, None).await;
    assert_eq!(book["claims"][0]["claim_id"], id.as_str());
    let (_, nothing) = call(&core, "GET", "/api/v1/proof/book?q=zebra", &page, None).await;
    assert!(nothing["claims"].as_array().unwrap().is_empty());
    let (_, today) = call(&core, "GET", "/api/v1/proof/checked-today", &page, None).await;
    assert_eq!(today["claims"][0]["claim_id"], id.as_str());
    // Wall: the evidence contributors get verdict cards.
    let (_, wall) = call(&core, "GET", "/api/v1/proof/wall/dame", &page, None).await;
    assert_eq!(wall["verdict_cards"][0]["stamp"]["verdict"], "MIXED");
    assert_eq!(wall["verdict_cards"][0]["their_evidence"][0]["key"], true);
    let (_, none) = call(&core, "GET", "/api/v1/proof/wall/knight", &page, None).await;
    assert!(none["verdict_cards"].as_array().unwrap().is_empty());

    // REOPEN needs new evidence; the old stamp stays in the history.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/reopen"),
        &page,
        Some(json!({"evidence": {"kind": "photo"}})),
    )
    .await;
    assert_eq!(status, 400);
    let (status, reopened) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/reopen"),
        &page,
        Some(json!({"evidence": evidence("original_source")})),
    )
    .await;
    assert_eq!(status, 200, "{reopened}");
    assert_eq!(reopened["status"], "gathering");
    assert_eq!(reopened["history"][0]["verdict"], "MIXED");
    assert!(reopened["history"][0]["reopened_at_unix"].is_u64());
    let newest = reopened["evidence"][0]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, again) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "outdated", "key_evidence": [newest]})),
    )
    .await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(
        again["history"].as_array().unwrap().len(),
        2,
        "no stamp is ever erased"
    );

    // Home lists, in time order.
    let (_, home) = call(&core, "GET", "/api/v1/proof/home", &page, None).await;
    assert_eq!(
        home["sentence"],
        "People bring claims here. Together we find the proof and stamp the answer."
    );
    assert_eq!(home["recently_settled"][0]["claim_id"], id.as_str());
    assert!(home["gathering_now"].as_array().unwrap().is_empty());

    // The claim's long argument rides the shared comment substrate.
    let (status, comment) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/comments"),
        &dame,
        Some(json!({"body": "Physics says otherwise."})),
    )
    .await;
    assert_eq!(status, 200, "{comment}");
    let (_, thread) = call(
        &core,
        "GET",
        &format!("/api/v1/proof/claims/{id}/comments"),
        &knight,
        None,
    )
    .await;
    assert_eq!(thread.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn check_this_carries_a_plaza_post_and_the_verdict_card_goes_back() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let page = invitee(dir.path(), "knight", "page", now);
    let core = spawn_core(dir.path()).await;
    let node = node_token(dir.path());

    let (status, topic) = call(
        &core,
        "POST",
        "/api/v1/plaza/topics",
        &node,
        Some(json!({"name": "Rumors", "rules": "Name your sources."})),
    )
    .await;
    assert_eq!(status, 200, "{topic}");
    let topic_id = topic["topic_id"].as_str().unwrap().to_string();
    let (status, post) = call(
        &core,
        "POST",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        &node,
        Some(json!({"body": "BREAKING: the moon is a hologram"})),
    )
    .await;
    assert_eq!(status, 200, "{post}");
    let post_id = post["post_id"].as_str().unwrap().to_string();

    // A post that does not stand cannot be carried.
    let (status, _) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        &page,
        Some(json!({"plaza_post_id": "nope"})),
    )
    .await;
    assert_eq!(status, 400);
    // "Check this": the post's words become the claim and its context.
    let (status, claim) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        &page,
        Some(json!({"plaza_post_id": post_id})),
    )
    .await;
    assert_eq!(status, 200, "{claim}");
    assert!(
        claim["text"]
            .as_str()
            .unwrap()
            .contains("the moon is a hologram")
    );
    assert!(claim["context"].as_str().unwrap().contains("BREAKING"));
    let id = claim["claim_id"].as_str().unwrap().to_string();
    let (_, found) = call(
        &core,
        "GET",
        &format!("/api/v1/proof/by-post/{post_id}"),
        &page,
        None,
    )
    .await;
    assert_eq!(found["claims"][0]["claim_id"], id.as_str());

    let (_, ev) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/evidence"),
        &page,
        Some(evidence("news_report")),
    )
    .await;
    let eid = ev["evidence"][0]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, stamped) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{id}/stamp"),
        &knight,
        Some(json!({"verdict": "FALSE", "key_evidence": [eid]})),
    )
    .await;
    assert_eq!(status, 200, "{stamped}");
    assert_eq!(stamped["plaza_card_posted"], true);
    let (_, posts) = call(
        &core,
        "GET",
        &format!("/api/v1/plaza/topics/{topic_id}/posts"),
        &node,
        None,
    )
    .await;
    let card = posts
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["parent_post_id"] == post_id.as_str())
        .expect("verdict card");
    let words = card["body"].as_str().unwrap();
    assert!(
        words.starts_with("Going around:") && words.contains("FALSE") && words.contains(&id),
        "{words}"
    );

    // A claim not from Plaza posts no card, and says so.
    let (_, plain) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        &page,
        Some(json!({"text": "Is the sky green?"})),
    )
    .await;
    let pid = plain["claim_id"].as_str().unwrap().to_string();
    let (_, ev) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{pid}/evidence"),
        &page,
        Some(evidence("document")),
    )
    .await;
    let eid = ev["evidence"][0]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, plain_stamp) = call(
        &core,
        "POST",
        &format!("/api/v1/proof/claims/{pid}/stamp"),
        &knight,
        Some(json!({"verdict": "FALSE", "key_evidence": [eid]})),
    )
    .await;
    assert_eq!(plain_stamp["plaza_card_posted"], false);
}

#[tokio::test]
async fn no_session_no_claim() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path()).await;
    let (_, claim) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        &knight,
        Some(json!({"text": "Is water wet?"})),
    )
    .await;
    assert!(claim["claim_id"].is_string());
    // A token that is no session at all reads nothing and asks nothing.
    let (status, _) = call(
        &core,
        "POST",
        "/api/v1/proof/claims",
        "not-a-session",
        Some(json!({"text": "x"})),
    )
    .await;
    assert_eq!(status, 401);
}
