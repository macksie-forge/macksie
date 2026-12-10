//! THE FAMILY VERSION over HTTP (KIDS-MODE.md §§1.2, 2, 3, 5 —
//! the family-version mode item, Core half): two households
//! built through the REAL bring-in roads (parent A + kid A,
//! parent B + kid B, an unrelated adult, and siblings for the
//! kin refusal) walking the whole mode on the wire — the friend
//! road with a parent's yes on each side, the end by one parent
//! alone, Talk and the kingdom mail held to the kid's whole
//! world, the THIS FEELS BAD reports and their stones moved by
//! a seated Table hand, the parent dashboard, a parent's hand
//! on their child's Drawer pins, and a kid's seed answers
//! founding no public boards. Lab accounts only; temp state
//! only; accounts.json untouched.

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

/// The lab device key the wire kids activate with (from the
/// (g) wire suite: a throwaway keypair's public half).
const KEY1_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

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

async fn spawn_core(dir: &Path) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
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
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await
            && response.status() == 200
        {
            break;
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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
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

/// Bring a child in through the real road and walk them
/// through the door with their own code: the parent's token
/// goes in, the child's token comes out.
async fn bring_in(
    client: &reqwest::Client,
    base: &str,
    parent_token: &str,
    child: &str,
    birth_year: u32,
) -> String {
    let (status, brought) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/family/bring-in",
        Some(parent_token),
        Some(json!({ "child_name": child, "birth_year": birth_year, "attestation": true })),
    )
    .await;
    assert_eq!(status, 200, "bring-in {child}: {brought}");
    let code = brought["code"].as_str().expect("kid code").to_string();
    let (status, begun) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/activate",
        None,
        Some(json!({ "username": child, "code": code })),
    )
    .await;
    assert_eq!(status, 200, "kid activate {child}: {begun}");
    let ticket = begun["ticket"].as_str().expect("ticket").to_string();
    let (status, completed) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/activate/complete",
        None,
        Some(json!({
            "ticket": ticket,
            "password": "correct horse battery",
            "backup_email": format!("{child}@example.com"),
            "device_pubkey": KEY1_SPKI,
        })),
    )
    .await;
    assert_eq!(status, 200, "kid complete {child}: {completed}");
    completed["access_token"]
        .as_str()
        .expect("kid access token")
        .to_string()
}

#[tokio::test]
async fn the_family_version_over_http() {
    let dir = TempDir::new().expect("temp dir");
    let now = now_unix();

    // Two households and an unrelated adult, on lab accounts —
    // seeded before the Core starts, as the wire suites do.
    let parenta = seed_member(dir.path(), "parenta", now);
    let parentb = seed_member(dir.path(), "parentb", now);
    let adult = seed_invitee(dir.path(), "parenta", "adult", now);

    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let client = reqwest::Client::new();
    let kida = bring_in(&client, base, &parenta, "kida", 2019).await;
    let kidb = bring_in(&client, base, &parentb, "kidb", 2020).await;
    // A sibling for kid A (kin), and a second child for
    // household B (a stranger kid to kid A).
    let kidc = bring_in(&client, base, &parenta, "kidc", 2021).await;
    let kidd = bring_in(&client, base, &parentb, "kidd", 2018).await;

    // ---- The friend road (§3) ----
    // Kin need no friendship, and no adult stands on this road.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&kida),
        Some(json!({ "other": "kidc" })),
    )
    .await;
    assert_eq!(status, 400, "kin request: {refusal}");
    assert!(refusal.to_string().contains("already family"), "{refusal}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&kida),
        Some(json!({ "other": "adult" })),
    )
    .await;
    assert_eq!(status, 400, "a kid cannot ask an adult");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&adult),
        Some(json!({ "other": "kida" })),
    )
    .await;
    assert_eq!(status, 400, "an adult cannot ask a kid");

    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&kida),
        Some(json!({ "other": "kidb" })),
    )
    .await;
    assert_eq!(status, 200, "request: {connection}");
    assert_eq!(connection["state"], "pending");
    let connection_id = connection["id"]
        .as_str()
        .expect("connection id")
        .to_string();

    // A parent linked to neither side learns nothing.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&adult),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 404, "a stranger parent approves nothing");
    // A kid cannot approve, and cannot end.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&kida),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 404, "a kid holds no approval hand");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/end",
        Some(&kida),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 404, "a kid holds no ending hand");

    // One side says yes: not yet friends.
    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&parenta),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 200, "approve a: {connection}");
    assert_eq!(connection["state"], "pending");
    assert_eq!(connection["approvals"]["a_side"], true);
    assert_eq!(connection["approvals"]["b_side"], false);

    // The other kid reads the pending request with its sides.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/friends",
        Some(&kidb),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["pending"].as_array().expect("pending").len(), 1);
    assert_eq!(view["pending"][0]["approvals"]["a_side"], true);
    assert!(view["friends"].as_array().expect("friends").is_empty());

    // The other side says yes: friends.
    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&parentb),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 200, "approve b: {connection}");
    assert_eq!(connection["state"], "friends");

    // A parent reads the queue (now empty) and the contacts.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/friends",
        Some(&parenta),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(view["approvals"].as_array().expect("queue").is_empty());
    let contacts = view["contacts"].as_array().expect("contacts");
    assert_eq!(
        contacts.len(),
        2,
        "both of household A's kids stand here: {view}"
    );
    let kida_contacts = contacts
        .iter()
        .find(|entry| entry["child"] == "kida")
        .expect("kida contacts");
    assert_eq!(
        kida_contacts["friends"].as_array().expect("friends").len(),
        1
    );
    assert_eq!(kida_contacts["friends"][0]["b"], "kidb");

    // ---- Talk, held to the kid's whole world (§§2–3) ----
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&kida),
        Some(json!({ "to": "kidb", "body": "hello from a" })),
    )
    .await;
    assert_eq!(status, 200, "friend to friend stands");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&kidc),
        Some(json!({ "to": "kida", "body": "hello sister" })),
    )
    .await;
    assert_eq!(status, 200, "kin to kin stands");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&parenta),
        Some(json!({ "to": "kida", "body": "hello from your parent" })),
    )
    .await;
    assert_eq!(status, 200, "a linked parent reaches their child");
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&kida),
        Some(json!({ "to": "kidd", "body": "hello stranger" })),
    )
    .await;
    assert_eq!(status, 403, "kid to stranger kid: {refusal}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&adult),
        Some(json!({ "to": "kida", "body": "hello kid" })),
    )
    .await;
    assert_eq!(status, 403, "an unrelated adult has no channel to a kid");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&parentb),
        Some(json!({ "to": "kida", "body": "hello from the other house" })),
    )
    .await;
    assert_eq!(
        status, 403,
        "the other household's parent has no channel either"
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&parenta),
        Some(json!({ "to": "adult", "body": "grown-ups as before" })),
    )
    .await;
    assert_eq!(status, 200, "grown-up Talk is unchanged");

    // ---- The kingdom mail, the same world (§2, space 2) ----
    // The gate answers before the mail-tied check, so a refused
    // letter is a 403 and an allowed one meets the plain
    // not-set words of a lab house with no mail tied.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/mail/send",
        Some(&kida),
        Some(json!({ "to": "kidb@macksie.com", "subject": "hi", "body": "hello" })),
    )
    .await;
    assert_eq!(
        status, 400,
        "a friend's letter passes the gate (mail itself is not tied)"
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/mail/send",
        Some(&kida),
        Some(json!({ "to": "kidd@macksie.com", "subject": "hi", "body": "hello" })),
    )
    .await;
    assert_eq!(status, 403, "no letter to a stranger kid");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/mail/send",
        Some(&kida),
        Some(json!({ "to": "someone@outside.example", "subject": "hi", "body": "hello" })),
    )
    .await;
    assert_eq!(status, 403, "no letters outside the kingdom for a kid");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/mail/send",
        Some(&adult),
        Some(json!({ "to": "kida@macksie.com", "subject": "hi", "body": "hello" })),
    )
    .await;
    assert_eq!(status, 403, "no letter from an unrelated adult to a kid");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/mail/send",
        Some(&parenta),
        Some(json!({ "to": "kida@macksie.com", "subject": "hi", "body": "hello" })),
    )
    .await;
    assert_eq!(status, 400, "a linked parent's letter passes the gate");

    // ---- Reports: THIS FEELS BAD (§5) ----
    let (status, report) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/reports",
        Some(&kida),
        Some(json!({ "subject_kind": "member", "subject_ref": "kidb", "why": "mean" })),
    )
    .await;
    assert_eq!(status, 200, "report: {report}");
    assert_eq!(report["state"], "received");
    let report_id = report["id"].as_str().expect("report id").to_string();
    // The tap alone, with no why, is a complete report too.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/reports",
        Some(&kidb),
        Some(json!({ "subject_kind": "talk", "subject_ref": "kida" })),
    )
    .await;
    assert_eq!(status, 200, "the tap alone stands");
    // A grown-up cannot tap it.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/reports",
        Some(&adult),
        Some(json!({ "subject_kind": "other", "subject_ref": "x", "why": "none" })),
    )
    .await;
    assert_eq!(status, 400, "adults do not tap This Feels Bad");

    // Parents read their own kids' reports; a stranger parent
    // reads nothing.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/reports",
        Some(&parenta),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["made"].as_array().expect("made").len(), 1, "{view}");
    assert_eq!(view["made"][0]["reporter"], "kida");
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/reports",
        Some(&parentb),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        view["made"].as_array().expect("made").len(),
        1,
        "kidb's tap: {view}"
    );
    assert_eq!(
        view["about"].as_array().expect("about").len(),
        1,
        "the report about kidb stands in the about pile: {view}"
    );
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/reports",
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(view["made"].as_array().expect("made").is_empty());
    assert!(view["about"].as_array().expect("about").is_empty());

    // The stones move by the Table's hand only.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/family/reports/{report_id}/state"),
        Some(&parenta),
        Some(json!({ "state": "looking" })),
    )
    .await;
    assert_eq!(status, 403, "no seat, no move: {refusal}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(&parenta),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200, "take a seat at the Table");
    let (status, moved) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/family/reports/{report_id}/state"),
        Some(&parenta),
        Some(json!({ "state": "looking" })),
    )
    .await;
    assert_eq!(status, 200, "the seated hand moves the stone: {moved}");
    assert_eq!(moved["state"], "looking");
    // The kid reads their own stone, moved.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/reports",
        Some(&kida),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["reports"][0]["state"], "looking");

    // ---- The dashboard (§1.2) ----
    let (status, dash) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/dashboard?child=kida",
        Some(&parenta),
        None,
    )
    .await;
    assert_eq!(status, 200, "dashboard: {dash}");
    assert_eq!(dash["child"], "kida");
    assert_eq!(dash["contacts"].as_array().expect("contacts").len(), 1);
    assert_eq!(dash["contacts"][0]["friend"], "kidb");
    assert_eq!(dash["contacts"][0]["approved_by_sides"]["a_side"], true);
    assert_eq!(dash["contacts"][0]["approved_by_sides"]["b_side"], true);
    assert!(dash["contacts"][0]["when"].as_u64().is_some());
    assert_eq!(dash["reports"]["made"].as_array().expect("made").len(), 1);
    assert!(
        dash.get("creations").is_none(),
        "no creations field: the ladder is a later slice"
    );
    // An unlinked parent and an unrelated adult learn nothing.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/dashboard?child=kida",
        Some(&parentb),
        None,
    )
    .await;
    assert_eq!(
        status, 404,
        "the other household's parent reads no dashboard"
    );
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/dashboard?child=kida",
        Some(&adult),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger reads no dashboard");

    // ---- Drawer pins by a parent's hand (§2, space 30) ----
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/pins",
        Some(&parentb),
        Some(json!({ "child": "kida", "pins": { "30": "org.example.messages" } })),
    )
    .await;
    assert_eq!(status, 404, "an unlinked parent sets no pins");
    let (status, saved) = call(
        &client, base, "POST", "/api/v1/family/pins", Some(&parenta),
        Some(json!({ "child": "kida", "pins": { "30": "org.example.messages", "7": "com.example.maps" } })),
    )
    .await;
    assert_eq!(status, 200, "parent curates: {saved}");
    assert_eq!(saved["pins"]["30"], "org.example.messages");
    // The same shape the own-pins road refuses is refused here.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/pins",
        Some(&parenta),
        Some(json!({ "child": "kida", "pins": { "33": "org.example.messages" } })),
    )
    .await;
    assert_eq!(status, 400, "no pin stands on the centre");
    // The kid reads their own pins, changed by the parent's hand.
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&kida),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["pins"]["30"], "org.example.messages",
        "the kid's pins: {me}"
    );
    assert_eq!(me["pins"]["7"], "com.example.maps");
    // And the dashboard carries the same pins.
    let (status, dash) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/dashboard?child=kida",
        Some(&parenta),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(dash["pins"]["30"], "org.example.messages");

    // ---- The end: one parent, instantly (§3, §9.3) ----
    let (status, ended) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/end",
        Some(&parentb),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 200, "end: {ended}");
    assert_eq!(ended["state"], "ended");
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/family/friends",
        Some(&kida),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(view["friends"].as_array().expect("friends").is_empty());
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&kida),
        Some(json!({ "to": "kidb", "body": "are you still there" })),
    )
    .await;
    assert_eq!(status, 403, "an ended friendship closes the Talk road");

    // ---- A kid's seed answers found no public boards (§1.1) ----
    let (status, planted) = call(
        &client, base, "POST", "/api/v1/seeds/plant", Some(&parenta),
        Some(json!({
            "invitee": "kidd",
            "seeds": [
                { "gift": "time", "declaration": "I mend what breaks.", "question": "What do you give?" },
                { "gift": "talent", "declaration": "I fix machines.", "question": "What can you make?" },
                { "gift": "treasure", "declaration": "Three dollars.", "question": "What do you treasure?" }
            ]
        })),
    )
    .await;
    assert_eq!(status, 200, "plant for a kid: {planted}");
    let seeds = planted["seeds"].as_array().expect("seeds").clone();
    for seed in &seeds {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, answered) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            Some(&kidd),
            Some(json!({ "kind": "text", "body": "my answer stays in the family" })),
        )
        .await;
        assert_eq!(status, 200, "kid answer: {answered}");
    }
    let (status, boards) = call(
        &client,
        base,
        "GET",
        "/api/v1/seeds/boards",
        Some(&kidd),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        boards["boards"].as_array().expect("boards").is_empty(),
        "a kid's answers found no public boards: {boards}"
    );
    let (status, entry) = call(
        &client,
        base,
        "GET",
        "/api/v1/seeds/entry-state",
        Some(&kidd),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(entry["answered"], 3, "the kid still enters: {entry}");

    // ---- The files rest private, and accounts.json is untouched ----
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for file in ["friends.json", "kid-reports.json"] {
            let mode = std::fs::metadata(dir.path().join(file))
                .expect("store file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "{file} rests owner-only");
        }
    }
    let _ = kidc;
    let _ = kidd;
}

#[tokio::test]
async fn me_never_carries_the_wake_house_credential() {
    // Phase 2 hardening: /api/v1/accounts/me once returned the
    // node-wide ntfy credential (`wake_auth_token`) to every member
    // session. Nothing consumed it; the field is gone, and this pin
    // keeps it gone. The member's own wake_topic/wake_base_url stay.
    let dir = TempDir::new().expect("temp dir");
    let now = now_unix();
    let parenta = seed_member(dir.path(), "parenta", now);
    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let client = reqwest::Client::new();
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&parenta),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        me.get("wake_auth_token").is_none(),
        "the node-wide wake credential must never ride a member session: {me}"
    );
    assert!(
        me.get("wake_base_url").is_some(),
        "the wake base stays: {me}"
    );
    drop(core);
}
