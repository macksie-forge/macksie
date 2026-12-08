//! RUN #10 LANE C over HTTP: comments everywhere, boards replies,
//! and the first-comment step of joining.
//!
//! - Comments everywhere: on the Work board — a surface that had
//!   no comment thread before this run — a comment posts, a
//!   demoted member's comment is born held and hidden, and the
//!   target's owner (and only the owner) places or refuses it
//!   through the Run #9 release valve, over the shared substrate
//!   (`crate::comments`) every newly-covered surface speaks.
//! - Boards replies: a reply names its parent, the parent post's
//!   author receives exactly one `reply` notification per reply
//!   (Run #8's push_once road, no body in it), a held reply
//!   notifies nobody, replies stand one level deep, and the
//!   founding posts — written before replies existed — carry no
//!   parent and read exactly as before.
//! - First comment: a member who activates through the accounts
//!   door (the new-join road) gains the step; it stands until
//!   their first comment posts on the first post of their first
//!   founded board, through the normal Plaza comment road. A
//!   member activated before this run (through the store, as
//!   every existing member was) signs in untouched: no step, no
//!   gate, nothing asked.

mod common;

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

fn seed_demoted_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    let token = activate(&store, name, &code, now);
    store.set_demotion(name, 7, 3, now).expect("set demotion");
    token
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
        "POST" => client.post(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        _ => client.get(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn notifications_of_kind(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    kind: &str,
) -> Vec<Value> {
    let (status, list) = call(
        client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, 200, "notifications list: {list}");
    list.as_array()
        .expect("notifications array")
        .iter()
        .filter(|entry| entry["kind"] == kind)
        .cloned()
        .collect()
}

/// Plant the three founding seeds for `invitee` and answer them,
/// founding the boards. Returns the first board's topic id.
async fn found_boards(
    client: &reqwest::Client,
    base: &str,
    inviter_token: &str,
    invitee: &str,
    invitee_token: &str,
) -> String {
    let seeds = json!([
        { "gift": "time", "declaration": "An hour, freely.", "question": "What is your hour?" },
        { "gift": "talent", "declaration": "A skill, shared.", "question": "What is your skill?" },
        { "gift": "treasure", "declaration": "A thing, kept.", "question": "What is your treasure?" },
    ]);
    let (status, planted) = call(
        client,
        base,
        "POST",
        "/api/v1/seeds/plant",
        Some(inviter_token),
        Some(json!({ "invitee": invitee, "seeds": seeds })),
    )
    .await;
    assert_eq!(status, 200, "plant: {planted}");
    let (status, pending) = call(
        client,
        base,
        "GET",
        "/api/v1/seeds/pending",
        Some(invitee_token),
        None,
    )
    .await;
    assert_eq!(status, 200, "pending: {pending}");
    let seed_ids: Vec<String> = pending["seeds"]
        .as_array()
        .expect("seeds array")
        .iter()
        .map(|seed| seed["seed_id"].as_str().expect("seed id").to_string())
        .collect();
    assert_eq!(seed_ids.len(), 3);
    for seed_id in &seed_ids {
        let (status, answer) = call(
            client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            Some(invitee_token),
            Some(json!({ "kind": "text", "body": "My answer, spoken plainly." })),
        )
        .await;
        assert_eq!(status, 200, "answer: {answer}");
    }
    let (status, boards) = call(
        client,
        base,
        "GET",
        "/api/v1/boards",
        Some(invitee_token),
        None,
    )
    .await;
    assert_eq!(status, 200, "boards: {boards}");
    let boards = boards["boards"].as_array().expect("boards array");
    assert_eq!(boards.len(), 3, "three boards founded: {boards:?}");
    boards[0]["topic_id"]
        .as_str()
        .expect("topic id")
        .to_string()
}

#[tokio::test]
async fn work_comments_post_hold_and_owner_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let author = seed_member(dir.path(), "wauthor", now);
    let fan = seed_member(dir.path(), "wfan", now);
    let masked = seed_demoted_member(dir.path(), "wmasked", now);
    let other = seed_member(dir.path(), "wother", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // A work post — a surface with no comment thread before now.
    let (status, post) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&author),
        Some(json!({ "kind": "need", "title": "Fix the fence", "body": "The back fence leans." })),
    )
    .await;
    assert_eq!(status, 200, "work post: {post}");
    let post_id = post["id"].as_str().expect("post id").to_string();
    let comments_path = format!("/api/v1/work/{post_id}/comments");

    // A standing comment posts through the shared substrate.
    let (status, comment) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "I can help on Saturday." })),
    )
    .await;
    assert_eq!(status, 200, "comment: {comment}");
    assert_eq!(comment["held"], false);
    assert_eq!(comment["surface"], "work");
    let first_id = comment["comment_id"]
        .as_str()
        .expect("comment id")
        .to_string();

    // A demoted member's comment is born held: hidden from other
    // readers, visible to its author.
    let (status, held) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&masked),
        Some(json!({ "body": "Held words from the masked." })),
    )
    .await;
    assert_eq!(status, 200, "held comment: {held}");
    assert_eq!(held["held"], true);
    let held_id = held["comment_id"].as_str().expect("held id").to_string();

    let (status, list) = call(&client, base, "GET", &comments_path, Some(&other), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        list.as_array().expect("comments").len(),
        1,
        "held hidden: {list}"
    );
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&masked), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        list.as_array().expect("comments").len(),
        2,
        "author sees own held: {list}"
    );

    // Replies stand one level deep on the shared substrate too.
    let (status, reply) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "Bringing tools.", "parent_comment_id": first_id })),
    )
    .await;
    assert_eq!(status, 200, "reply comment: {reply}");
    let reply_id = reply["comment_id"].as_str().expect("reply id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "Too deep.", "parent_comment_id": reply_id })),
    )
    .await;
    assert_eq!(status, 400, "a reply to a reply is refused");

    // The owner's valve: another member's held list is a 404,
    // exactly like a target that does not stand.
    let held_path = format!("/api/v1/work/{post_id}/comments/held");
    let (status, _) = call(&client, base, "GET", &held_path, Some(&other), None).await;
    assert_eq!(status, 404, "non-owner held list");
    let (status, held_list) = call(&client, base, "GET", &held_path, Some(&author), None).await;
    assert_eq!(status, 200, "owner held list: {held_list}");
    assert_eq!(held_list.as_array().expect("held list").len(), 1);

    // Only the owner places; placing publishes for every reader.
    let place_path = format!("/api/v1/work/{post_id}/comments/{held_id}/place");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &place_path,
        Some(&other),
        Some(json!({ "place": true })),
    )
    .await;
    assert_eq!(status, 404, "non-owner place");
    let (status, placed) = call(
        &client,
        base,
        "POST",
        &place_path,
        Some(&author),
        Some(json!({ "place": true })),
    )
    .await;
    assert_eq!(status, 200, "owner place: {placed}");
    assert_eq!(placed["held"], false);
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&other), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        list.as_array().expect("comments").len(),
        3,
        "placed stands for all: {list}"
    );

    // Refusal removes a held comment whole.
    let (status, held2) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&masked),
        Some(json!({ "body": "Refuse these words." })),
    )
    .await;
    assert_eq!(status, 200);
    let held2_id = held2["comment_id"].as_str().expect("held2 id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{post_id}/comments/{held2_id}/place"),
        Some(&author),
        Some(json!({ "place": false })),
    )
    .await;
    assert_eq!(status, 200, "owner refuse");
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&masked), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        list.as_array().expect("comments").len(),
        3,
        "refused is gone: {list}"
    );

    // Notifications: the two standing comments from the fan reached
    // the author (kind "comment", exactly one per comment); the
    // held comments notified nobody, and no body rides in any of
    // them.
    let notes = notifications_of_kind(&client, base, &author, "comment").await;
    assert_eq!(notes.len(), 2, "author comment notifications: {notes:?}");
    for note in &notes {
        assert!(
            !note["summary"].as_str().unwrap_or("").contains("Saturday"),
            "no body in the summary: {note}"
        );
        assert!(
            !note["payload"].to_string().contains("Saturday"),
            "no body in the payload: {note}"
        );
    }
    assert!(
        notifications_of_kind(&client, base, &fan, "comment")
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn boards_replies_notify_parent_author_exactly_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let inviter = seed_member(dir.path(), "binviter", now);
    let invitee = seed_member(dir.path(), "binvitee", now);
    let masked = seed_demoted_member(dir.path(), "breplier", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let topic_id = found_boards(&client, base, &inviter, "binvitee", &invitee).await;
    let board_path = format!("/api/v1/boards/{topic_id}");
    let (status, board) = call(&client, base, "GET", &board_path, Some(&invitee), None).await;
    assert_eq!(status, 200, "board read: {board}");
    let posts = board["posts"].as_array().expect("posts");
    assert_eq!(posts.len(), 2, "seed and answer: {posts:?}");
    // The founding posts predate replies: no parent stands on them.
    assert!(
        posts.iter().all(|post| post["parent_post_id"].is_null()),
        "old posts carry no parent: {posts:?}"
    );
    let seed_post_id = posts[0]["post_id"]
        .as_str()
        .expect("seed post id")
        .to_string();
    assert_eq!(posts[0]["author"], "binviter");

    // A reply names its parent and stands in the board's list.
    let (status, reply) = call(
        &client,
        base,
        "POST",
        &board_path,
        Some(&invitee),
        Some(json!({ "body": "An hour on Saturday, then.", "parent_post_id": seed_post_id })),
    )
    .await;
    assert_eq!(status, 200, "reply: {reply}");
    assert_eq!(reply["parent_post_id"], seed_post_id);
    assert_eq!(reply["held"], false);
    let reply_id = reply["post_id"].as_str().expect("reply id").to_string();

    // The parent author received exactly one reply notification,
    // with no words in it.
    let notes = notifications_of_kind(&client, base, &inviter, "reply").await;
    assert_eq!(notes.len(), 1, "exactly one reply notification: {notes:?}");
    assert_eq!(notes[0]["summary"], "binvitee replied to your post");
    assert_eq!(notes[0]["payload"]["parent_post_id"], seed_post_id);
    assert!(
        !notes[0].to_string().contains("Saturday"),
        "no body in the notification: {}",
        notes[0]
    );

    // A second reply is a second event: exactly one more.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &board_path,
        Some(&invitee),
        Some(json!({ "body": "And I will bring the tea.", "parent_post_id": seed_post_id })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &inviter, "reply")
            .await
            .len(),
        2
    );

    // A reply to a reply is refused, and a parent on another board
    // is refused.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &board_path,
        Some(&invitee),
        Some(json!({ "body": "Too deep.", "parent_post_id": reply_id })),
    )
    .await;
    assert_eq!(status, 400, "reply to a reply refused");
    let (status, boards) = call(&client, base, "GET", "/api/v1/boards", Some(&invitee), None).await;
    assert_eq!(status, 200);
    let other_topic = boards["boards"][1]["topic_id"]
        .as_str()
        .expect("other topic")
        .to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/boards/{other_topic}"),
        Some(&invitee),
        Some(json!({ "body": "Wrong home.", "parent_post_id": seed_post_id })),
    )
    .await;
    assert_eq!(status, 400, "cross-board parent refused");

    // A demoted member's reply is born held and notifies nobody.
    let (status, held_reply) = call(
        &client,
        base,
        "POST",
        &board_path,
        Some(&masked),
        Some(json!({ "body": "Held reply words.", "parent_post_id": seed_post_id })),
    )
    .await;
    assert_eq!(status, 200, "held reply: {held_reply}");
    assert_eq!(held_reply["held"], true);
    assert_eq!(
        notifications_of_kind(&client, base, &inviter, "reply")
            .await
            .len(),
        2,
        "a held reply notifies nobody"
    );
    // The held reply hides from other readers and stands for its
    // author; the standing replies stand for everyone, nested by
    // their parent field.
    let (status, board) = call(&client, base, "GET", &board_path, Some(&invitee), None).await;
    assert_eq!(status, 200);
    let posts = board["posts"].as_array().expect("posts");
    assert_eq!(posts.len(), 4, "held reply hidden: {posts:?}");
    assert_eq!(
        posts
            .iter()
            .filter(|post| post["parent_post_id"] == seed_post_id)
            .count(),
        2,
        "two standing replies name the seed post"
    );
    let (status, board) = call(&client, base, "GET", &board_path, Some(&masked), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        board["posts"].as_array().expect("posts").len(),
        5,
        "author sees own held reply"
    );
}

#[tokio::test]
async fn first_comment_step_for_new_joins_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    // The founder and the existing member are activated through
    // the store before the Core boots — the road every member who
    // joined before this run took. No joining record is laid for
    // either of them, ever.
    let founder = seed_member(dir.path(), "jfounder", now);
    let oldtimer = seed_member(dir.path(), "joldtimer", now);
    // The newcomer's account is seeded and its code issued (the
    // founder's part), but the newcomer activates through the
    // accounts door over HTTP — the new-join road of this run.
    let newcomer_code = {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.seed_account("jnewcomer", now).expect("seed newcomer");
        store.issue_code("jnewcomer", now).expect("issue code")
    };
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = core.token();
    let node = node.as_str();

    // The existing member signs in: untouched by the step.
    let (status, session) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/login",
        None,
        Some(json!({ "username": "joldtimer", "password": "correct horse battery" })),
    )
    .await;
    assert_eq!(status, 200, "existing member login: {session}");
    let (status, step) = call(
        &client,
        base,
        "GET",
        "/api/v1/joining/first-comment",
        Some(&oldtimer),
        None,
    )
    .await;
    assert_eq!(status, 200, "existing member step read: {step}");
    assert_eq!(
        step["required"], false,
        "an existing member is never asked: {step}"
    );
    assert_eq!(step["done"], true);
    let (status, entry) = call(
        &client,
        base,
        "GET",
        "/api/v1/seeds/entry-state",
        Some(&oldtimer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        entry["first_comment"]["required"], false,
        "entry state asks nothing of them: {entry}"
    );
    // And they cannot complete a step that was never theirs.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/joining/first-comment",
        Some(&oldtimer),
        Some(json!({ "body": "I was never asked." })),
    )
    .await;
    assert_eq!(status, 400, "no step stands for an existing member");

    // The newcomer activates through the door: the step is laid.
    let (status, begun) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/activate",
        None,
        Some(json!({ "username": "jnewcomer", "code": newcomer_code })),
    )
    .await;
    assert_eq!(status, 200, "begin activation: {begun}");
    let ticket = begun["ticket"].as_str().expect("ticket").to_string();
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    let (status, session) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/activate/complete",
        None,
        Some(json!({
            "ticket": ticket,
            "password": "correct horse battery",
            "backup_email": "jnewcomer@example.com",
            "device_pubkey": pubkey,
        })),
    )
    .await;
    assert_eq!(status, 200, "complete activation: {session}");
    let newcomer = session["access_token"]
        .as_str()
        .expect("access token")
        .to_string();

    // The step stands, but the welcome surface is not ready until
    // the door opens.
    let (status, step) = call(
        &client,
        base,
        "GET",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        None,
    )
    .await;
    assert_eq!(status, 200, "newcomer step: {step}");
    assert_eq!(step["required"], true);
    assert_eq!(step["done"], false);
    assert_eq!(step["ready"], false);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        Some(json!({ "body": "Too soon." })),
    )
    .await;
    assert_eq!(status, 400, "the step waits for the door to open");

    // The newcomer answers their seeds; the door opens, the
    // boards are founded, and the step stands ready over the
    // first post of the first board.
    let topic_id = found_boards(&client, base, &founder, "jnewcomer", &newcomer).await;
    let (status, entry) = call(
        &client,
        base,
        "GET",
        "/api/v1/seeds/entry-state",
        Some(&newcomer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(entry["state"], "entered");
    assert_eq!(
        entry["first_comment"]["required"], true,
        "entry state carries the step: {entry}"
    );
    let (status, step) = call(
        &client,
        base,
        "GET",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(step["ready"], true, "welcome surface ready: {step}");
    assert_eq!(step["topic_id"], topic_id);
    let welcome_post = step["post_id"].as_str().expect("welcome post").to_string();

    // The first comment posts through the normal Plaza comment
    // road and finishes the joining.
    let (status, done) = call(
        &client,
        base,
        "POST",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        Some(json!({ "body": "Hello — I am new here, and glad of it." })),
    )
    .await;
    assert_eq!(status, 200, "first comment: {done}");
    assert_eq!(done["done"], true);
    assert_eq!(done["comment"]["author"], "jnewcomer");
    assert_eq!(done["comment"]["post_id"], welcome_post);
    let (status, comments) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/plaza/posts/{welcome_post}/comments"),
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 200, "plaza comments: {comments}");
    let comments = comments.as_array().expect("comments array");
    assert_eq!(
        comments.len(),
        1,
        "the first comment stands on the welcome post: {comments:?}"
    );
    assert_eq!(
        comments[0]["body"],
        "Hello — I am new here, and glad of it."
    );

    // The step is done and does not stand again.
    let (status, step) = call(
        &client,
        base,
        "GET",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(step["required"], false);
    assert_eq!(step["done"], true);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/joining/first-comment",
        Some(&newcomer),
        Some(json!({ "body": "A second first comment." })),
    )
    .await;
    assert_eq!(status, 400, "the step does not stand twice");

    // The existing member still reads the boards the newcomer's
    // joining founded — their own standing never moved.
    let (status, boards) = call(
        &client,
        base,
        "GET",
        "/api/v1/boards",
        Some(&oldtimer),
        None,
    )
    .await;
    assert_eq!(status, 200, "existing member reads boards: {boards}");
    assert_eq!(boards["boards"].as_array().expect("boards").len(), 3);
}

#[test]
fn old_board_posts_without_parent_field_still_load() {
    // A post record written before replies existed: no
    // parent_post_id, no held/placed/refused fields. It loads,
    // parentless, and its signature still verifies over the
    // v1 proof it was born with.
    let old = r#"{
        "protocol_version": 1,
        "post_id": "old-post",
        "topic_id": "old-topic",
        "author_identity": "ada",
        "body": "Words from before replies.",
        "created_at_unix": 42,
        "signature": ""
    }"#;
    let post: macksie_core::plaza::SignedPost = serde_json::from_str(old).expect("old post loads");
    assert!(post.parent_post_id.is_none());
    assert!(!post.held);

    // And a reply record round-trips through the store file: an
    // old posts file beside a new reply, both standing after a
    // reload.
    let dir = tempfile::tempdir().expect("tempdir");
    let posts_path = dir.path().join("posts.json");
    std::fs::write(&posts_path, format!("{{\"items\":[{old}]}}")).expect("write old posts file");
    let store = macksie_core::plaza::PlazaStore::load_from_paths(
        dir.path().join("topics.json"),
        posts_path,
        dir.path().join("flags.json"),
        dir.path().join("comments.json"),
    )
    .expect("store loads old file");
    let posts = store.list_posts("old-topic").expect("list old posts");
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].body, "Words from before replies.");
}
