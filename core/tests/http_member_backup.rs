//! MEMBER BACKUP RESTORE PROOF over the real roads (FINISH-EVERYTHING
//! Step 3, 2026-12-01): a lab member's world is made on lab Core A
//! through the real account + planner roads, sealed by the real
//! member-backup produce path (`setup` / `set-holder` / `run`, the
//! exact functions the `member-backup` CLI wraps) onto a separate lab
//! holder, and restored onto a FRESH lab Core B through the real
//! restore path with only the member's own three facts (holder
//! address, pairing token, recovery code). On B the member signs in
//! with their own password and the concrete artefacts made on A —
//! the planner list, its items, the account itself — are read back
//! over HTTP and compared. The negative checks stand beside it:
//! a wrong recovery code fails closed and writes nothing, another
//! member's pairing token cannot reach this member's snapshots, and
//! a tampered held chunk refuses the whole restore. Lab accounts
//! only; temp state only; the live node is never touched.

use macksie_core::{accounts, member_backup};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

const MEMBER: &str = "labmember";
const OTHER: &str = "otherlab";
const PASSWORD: &str = "correct horse battery";
const LIST_NAME: &str = "Backup Proof List";
const ITEM_ONE: &str = "restore-me-first-item";
const ITEM_TWO: &str = "restore-me-second-item";

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

/// Boots a Core on `dir` with the caller's config, waits for health,
/// and returns (url, handle). The caller owns stopping it.
async fn boot(dir: &Path, config: Value) -> (String, macksie_core::CoreHandle) {
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    boot_restored(dir).await
}

/// Boots a Core on `dir` WITHOUT rewriting core.json — the shape a
/// restored world is met in: whatever config travelled in the backup
/// is the config the fresh Core wakes under.
async fn boot_restored(dir: &Path) -> (String, macksie_core::CoreHandle) {
    let text = std::fs::read_to_string(dir.join("core.json")).expect("read core.json");
    let config: Value = serde_json::from_str(&text).expect("parse core.json");
    let port = config["listen_port"].as_u64().expect("listen port") as u16;
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(response) = client.get(format!("{url}/health")).send().await
            && response.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    (url, handle)
}

fn base_config(port: u16) -> Value {
    json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "backup_member_name": MEMBER,
    })
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store
        .begin_activation(name, code, now)
        .expect("begin activation");
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
    let session = store
        .complete_activation(
            &ticket,
            PASSWORD,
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
    store.mark_founding(name, now).expect("mark founding");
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

/// A standing lab holder: its own temp state, paired for both lab
/// members, serving on its own port in a thread (the market tests'
/// shape). Returns everything the member side needs.
struct LabHolder {
    _dir: TempDir,
    path: PathBuf,
    address: String,
    token: String,
    other_token: String,
}

async fn stand_holder() -> LabHolder {
    let dir = TempDir::new().expect("holder tempdir");
    let path = dir.path().to_path_buf();
    let token = member_backup::pair_member(Some(&path), MEMBER).expect("pair member");
    let other_token = member_backup::pair_member(Some(&path), OTHER).expect("pair other");
    let port = free_port().await;
    let config = json!({
        "backup_holder_enabled": true,
        "backup_holder_port": port,
        "backup_quota_bytes_per_member": 20 * 1024 * 1024 * 1024u64,
    });
    std::fs::write(path.join("core.json"), config.to_string()).expect("holder config");
    let serve_path = path.clone();
    std::thread::spawn(move || {
        let _ = member_backup::serve_holder(Some(&serve_path));
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the holder never woke"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    LabHolder {
        address: format!("http://127.0.0.1:{port}"),
        _dir: dir,
        path,
        token,
        other_token,
    }
}

/// Makes the member's world on a fresh lab state dir through the
/// real roads (account activation, then planner list + items over
/// HTTP), stops the Core, then seals the world through the real
/// produce path. Returns (state dir, recovery code, A listen port).
async fn make_backed_up_world(holder: &LabHolder) -> (TempDir, String, u16) {
    let dir = TempDir::new().expect("member tempdir");
    let state = dir.path().to_path_buf();
    let now = now_unix();
    let session = seed_member(&state, MEMBER, now);
    let port = free_port().await;
    let (url, handle) = boot(&state, base_config(port)).await;
    let client = reqwest::Client::new();

    let (status, list) = call(
        &client,
        &url,
        "POST",
        "/api/v1/planner/lists",
        Some(&session),
        Some(json!({ "name": LIST_NAME, "kind": "list" })),
    )
    .await;
    assert_eq!(status, 200, "create list: {list}");
    let list_id = list["id"].as_str().expect("list id").to_string();
    for words in [ITEM_ONE, ITEM_TWO] {
        let (status, item) = call(
            &client,
            &url,
            "POST",
            &format!("/api/v1/planner/lists/{list_id}/items"),
            Some(&session),
            Some(json!({ "words": words })),
        )
        .await;
        assert_eq!(status, 200, "create item {words}: {item}");
    }
    handle.stop().await.expect("stop Core A");

    // The real produce path, exactly as the CLI drives it.
    let code = member_backup::setup_backup(Some(&state), false)
        .expect("setup backup")
        .expect("a recovery code on first setup");
    member_backup::set_holder(Some(&state), &holder.address, &holder.token).expect("set holder");
    let report = member_backup::run_backup(Some(&state)).expect("run backup");
    assert!(
        report.complete,
        "the lab world must fit the trickle: {report:?}"
    );
    assert!(
        report.files >= 3,
        "the world is more than one file: {report:?}"
    );
    (dir, code, port)
}

#[tokio::test]
async fn member_backup_restore_round_trip_over_http() {
    let holder = stand_holder().await;
    let (_a_dir, code, _a_port) = make_backed_up_world(&holder).await;
    let a_state = _a_dir.path().to_path_buf();

    // The holder really holds the sealed world, and cannot read it:
    // what stands on its disk is chunks + a signed envelope, no
    // plaintext planner or accounts file anywhere.
    let held = member_backup::list_held(Some(&holder.path)).expect("list held");
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].0, MEMBER);
    assert_eq!(held[0].1, 1, "exactly one snapshot held");
    assert!(held[0].2 > 0, "sealed bytes held");

    let a_accounts = std::fs::read(a_state.join("accounts.json")).expect("A accounts");
    let a_planner = std::fs::read(a_state.join("planner.json")).expect("A planner");
    let a_identity = std::fs::read(a_state.join("identity.json")).expect("A identity");

    // Fresh Core B: an empty state dir and the member's own three
    // facts — holder address, pairing token, recovery code.
    let b_dir = TempDir::new().expect("fresh tempdir");
    let b_state = b_dir.path().to_path_buf();
    let manifest =
        member_backup::restore_backup(Some(&b_state), &holder.address, &holder.token, &code, false)
            .expect("restore onto fresh Core B");
    assert_eq!(manifest.member, MEMBER);
    let names: Vec<&str> = manifest.files.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"accounts.json"),
        "accounts travel: {names:?}"
    );
    assert!(
        names.contains(&"planner.json"),
        "planner travels: {names:?}"
    );
    assert!(
        names.contains(&"identity.json"),
        "identity travels: {names:?}"
    );
    assert!(
        names.contains(&"keys.json"),
        "device keys travel: {names:?}"
    );

    // Byte-for-byte: the restored artefacts ARE the artefacts A made.
    assert_eq!(
        std::fs::read(b_state.join("accounts.json")).expect("B accounts"),
        a_accounts
    );
    assert_eq!(
        std::fs::read(b_state.join("planner.json")).expect("B planner"),
        a_planner
    );
    assert_eq!(
        std::fs::read(b_state.join("identity.json")).expect("B identity"),
        a_identity
    );

    // B wakes under the restored config (no config rewrite) and the
    // member signs in with their own password — a fresh session,
    // minted on B.
    let (url, handle) = boot_restored(&b_state).await;
    let client = reqwest::Client::new();
    let (status, login) = call(
        &client,
        &url,
        "POST",
        "/api/v1/accounts/login",
        None,
        Some(json!({ "username": MEMBER, "password": PASSWORD })),
    )
    .await;
    assert_eq!(status, 200, "login on restored Core: {login}");
    let session = login["access_token"]
        .as_str()
        .expect("access token")
        .to_string();

    let (status, me) = call(
        &client,
        &url,
        "GET",
        "/api/v1/accounts/me",
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "me on restored Core: {me}");
    assert_eq!(me["account_name"], MEMBER);

    // The planner artefacts, read back over B's own roads: the list
    // by its name, both items by their exact words, open count 2.
    let (status, lists) = call(
        &client,
        &url,
        "GET",
        "/api/v1/planner/lists",
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "{lists}");
    let lists = lists["lists"].as_array().expect("lists");
    assert_eq!(lists.len(), 1, "{lists:?}");
    assert_eq!(lists[0]["name"], LIST_NAME);
    assert_eq!(lists[0]["open"], 2);
    let list_id = lists[0]["id"].as_str().expect("list id").to_string();
    let (status, detail) = call(
        &client,
        &url,
        "GET",
        &format!("/api/v1/planner/lists/{list_id}"),
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "{detail}");
    let items = detail["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "{items:?}");
    let mut words: Vec<&str> = items
        .iter()
        .map(|item| item["words"].as_str().expect("words"))
        .collect();
    words.sort();
    assert_eq!(words, vec![ITEM_ONE, ITEM_TWO]);

    handle.stop().await.expect("stop Core B");
}

#[tokio::test]
async fn member_backup_restore_refuses_wrong_code_cross_member_and_tamper() {
    let holder = stand_holder().await;
    let (_a_dir, code, _a_port) = make_backed_up_world(&holder).await;

    // Wrong recovery code: fails closed, and the fresh state dir
    // gains no identity — nothing is written before the key opens.
    let wrong_dir = TempDir::new().expect("wrong-code tempdir");
    let error = member_backup::restore_backup(
        Some(wrong_dir.path()),
        &holder.address,
        &holder.token,
        "0000-0000-0000-0000-0000-0000-0000-0000",
        false,
    )
    .expect_err("a wrong recovery code must refuse");
    assert!(
        error.contains("did not open the backup key"),
        "unexpected refusal: {error}"
    );
    assert!(!wrong_dir.path().join("identity.json").exists());
    assert!(!wrong_dir.path().join("accounts.json").exists());

    // Another member's pairing token: the holder scopes every road
    // by pairing, so OTHER's token sees no snapshots of MEMBER's —
    // the restore is refused before any envelope is fetched.
    let cross_dir = TempDir::new().expect("cross-member tempdir");
    let error = member_backup::restore_backup(
        Some(cross_dir.path()),
        &holder.address,
        &holder.other_token,
        &code,
        false,
    )
    .expect_err("another member's token must not restore this backup");
    assert!(
        error.contains("holds no snapshots"),
        "unexpected refusal: {error}"
    );
    assert!(!cross_dir.path().join("identity.json").exists());

    // A bogus token is refused by the holder outright.
    let bogus_dir = TempDir::new().expect("bogus-token tempdir");
    let error = member_backup::restore_backup(
        Some(bogus_dir.path()),
        &holder.address,
        "BOGUSTOKENBOGUSTOKEN",
        &code,
        false,
    )
    .expect_err("a bogus token must be refused");
    assert!(
        error.contains("401") || error.contains("snapshots"),
        "unexpected refusal: {error}"
    );
    assert!(!bogus_dir.path().join("identity.json").exists());

    // Tamper with one held chunk on the holder's disk: the content
    // address no longer matches, and the restore refuses whole —
    // again, nothing written.
    let chunks_dir = holder.path.join("held-backups").join(MEMBER).join("chunks");
    let chunk_name = std::fs::read_dir(&chunks_dir)
        .expect("read held chunks")
        .next()
        .expect("a held chunk")
        .expect("chunk entry")
        .file_name()
        .to_string_lossy()
        .into_owned();
    let chunk_path = chunks_dir.join(&chunk_name);
    let original = std::fs::read(&chunk_path).expect("read held chunk");
    let mut tampered = original.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    std::fs::write(&chunk_path, &tampered).expect("tamper held chunk");

    let tamper_dir = TempDir::new().expect("tamper tempdir");
    let error = member_backup::restore_backup(
        Some(tamper_dir.path()),
        &holder.address,
        &holder.token,
        &code,
        false,
    )
    .expect_err("a tampered chunk must refuse the restore");
    assert!(
        error.contains("does not match its content address") || error.contains("integrity check"),
        "unexpected refusal: {error}"
    );
    assert!(!tamper_dir.path().join("identity.json").exists());
    assert!(!tamper_dir.path().join("accounts.json").exists());

    // Put the genuine chunk back: the same three facts restore the
    // world again — the refusals above were the tamper's, not the
    // member's.
    std::fs::write(&chunk_path, &original).expect("restore held chunk");
    let ok_dir = TempDir::new().expect("ok tempdir");
    let manifest = member_backup::restore_backup(
        Some(ok_dir.path()),
        &holder.address,
        &holder.token,
        &code,
        false,
    )
    .expect("restore succeeds again with the genuine chunk");
    assert_eq!(manifest.member, MEMBER);
    assert!(ok_dir.path().join("accounts.json").exists());
}

// ---------------------------------------------------------------------------
// WAVE 3 OWED PIN (2026-12-02): a per-device arrangement copy
// survives a real member-backup produce -> restore round trip.
// The Wave 3 lane pinned by construction that arrangements.json
// rides the backup's recursive member_world_files walk (it is
// not in EXCLUDED_FILES); this test pins it by the road itself:
// a lab member's shared arrangement and a standing device copy
// are made on lab Core A through the real arrangement roads,
// sealed through the real produce path onto a separate lab
// holder, and restored onto a FRESH lab Core B with only the
// member's own three facts. The restored arrangements.json is
// byte-identical to the source (shared + devices sections
// whole), and on B a device-keyed read returns the copy's
// effective arrangement while a keyless read returns the
// shared one.
// ---------------------------------------------------------------------------

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Makes the member's world on a fresh lab state dir through the
/// real roads (account activation, then the shared arrangement
/// and one desk's own copy over HTTP), stops the Core, then seals
/// the world through the real produce path. The shared truth
/// quiets space 4; the desk copy un-quiets space 4 (an explicit
/// house-default entry — a real difference, the override) and
/// pins space 9, so the copy differs from the shared arrangement
/// in two unlike ways. Returns (state dir, recovery code, the
/// source arrangements.json bytes A stood with).
async fn make_backed_up_world_with_device_copy(holder: &LabHolder) -> (TempDir, String, Vec<u8>) {
    let dir = TempDir::new().expect("member tempdir");
    let state = dir.path().to_path_buf();
    let now = now_unix();
    let session = seed_member(&state, MEMBER, now);
    let port = free_port().await;
    let (url, handle) = boot(&state, base_config(port)).await;
    let client = reqwest::Client::new();

    // The shared arrangement, written whole the Wave 1 way:
    // space 4 quiet on every device.
    let (status, answer) = call(
        &client,
        &url,
        "POST",
        "/api/v1/arrangement",
        Some(&session),
        Some(json!({ "arrangement": { "version": 1, "spaces": { "4": { "quiet": true } }, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 200, "write shared arrangement: {answer}");

    // This desk's own copy: space 9 pinned here only, and
    // space 4 standing at the house default here (the explicit
    // empty entry overrides the shared quiet on this desk).
    let (status, answer) = call(
        &client,
        &url,
        "POST",
        "/api/v1/arrangement/device",
        Some(&session),
        Some(json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": { "4": {}, "9": { "pinned": true } }, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 200, "write device copy: {answer}");
    assert_eq!(
        answer["device"]["copy"]["spaces"]["9"]["pinned"], true,
        "the copy stands on A: {answer}"
    );
    assert_eq!(
        answer["device"]["copy"]["spaces"]["4"],
        json!({}),
        "the explicit-default override stands in the copy on A: {answer}"
    );

    handle.stop().await.expect("stop Core A");

    // The bytes on disk (sealed at rest) are what travels, byte for byte.
    let source = std::fs::read(state.join("arrangements.json")).expect("A arrangements");
    let opened = macksie_core::state_seal::read(state.join("arrangements.json"))
        .expect("A arrangements opens");
    assert!(
        String::from_utf8_lossy(&opened).contains("lab-desk"),
        "the source file carries the device copy"
    );

    // The real produce path, exactly as the CLI drives it.
    let code = member_backup::setup_backup(Some(&state), false)
        .expect("setup backup")
        .expect("a recovery code on first setup");
    member_backup::set_holder(Some(&state), &holder.address, &holder.token).expect("set holder");
    let report = member_backup::run_backup(Some(&state)).expect("run backup");
    assert!(
        report.complete,
        "the lab world must fit the trickle: {report:?}"
    );
    (dir, code, source)
}

#[tokio::test]
async fn device_arrangement_copy_survives_member_backup_restore_round_trip() {
    let holder = stand_holder().await;
    let (_a_dir, code, source) = make_backed_up_world_with_device_copy(&holder).await;
    let source_sha256 = sha256_hex(&source);

    // Fresh Core B: an empty state dir and the member's own three
    // facts — holder address, pairing token, recovery code.
    let b_dir = TempDir::new().expect("fresh tempdir");
    let b_state = b_dir.path().to_path_buf();
    let manifest =
        member_backup::restore_backup(Some(&b_state), &holder.address, &holder.token, &code, false)
            .expect("restore onto fresh Core B");
    assert_eq!(manifest.member, MEMBER);
    let names: Vec<&str> = manifest.files.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"arrangements.json"),
        "arrangements travel in the manifest: {names:?}"
    );

    // Byte-for-byte, shared + devices sections whole: the
    // restored arrangements.json IS the file A stood with.
    let restored = std::fs::read(b_state.join("arrangements.json")).expect("B arrangements");
    let restored_sha256 = sha256_hex(&restored);
    eprintln!("arrangements.json source sha256: {source_sha256}");
    eprintln!("arrangements.json restored sha256: {restored_sha256}");
    assert_eq!(restored_sha256, source_sha256);
    assert_eq!(
        restored, source,
        "restored arrangements.json is byte-identical"
    );

    // B wakes under the restored config (no config rewrite) and
    // the member signs in with their own password.
    let (url, handle) = boot_restored(&b_state).await;
    let client = reqwest::Client::new();
    let (status, login) = call(
        &client,
        &url,
        "POST",
        "/api/v1/accounts/login",
        None,
        Some(json!({ "username": MEMBER, "password": PASSWORD })),
    )
    .await;
    assert_eq!(status, 200, "login on restored Core: {login}");
    let session = login["access_token"]
        .as_str()
        .expect("access token")
        .to_string();

    // A device-keyed read on the restored Core returns the
    // copy's effective arrangement: space 9 pinned, space 4
    // back at the house default (not quiet), and the standing
    // copy itself carried whole under device.copy.
    let (status, desk) = call(
        &client,
        &url,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "device read on restored Core: {desk}");
    assert_eq!(desk["device"]["key"], "lab-desk");
    assert_eq!(
        desk["device"]["copy"]["spaces"]["9"]["pinned"], true,
        "the restored copy stands: {desk}"
    );
    assert_eq!(
        desk["device"]["copy"]["spaces"]["4"],
        json!({}),
        "the restored override stands in the copy: {desk}"
    );
    assert_eq!(
        desk["arrangement"]["spaces"]["9"]["pinned"], true,
        "the desk reads its copy's pin: {desk}"
    );
    assert!(
        desk["arrangement"]["spaces"].get("4").is_none(),
        "the desk's override un-quiets space 4 in its effective arrangement: {desk}"
    );
    assert_eq!(
        desk["shared"]["spaces"]["4"]["quiet"], true,
        "the shared truth under the copy is untouched: {desk}"
    );
    assert!(
        desk["shared"]["spaces"].get("9").is_none(),
        "the shared truth never gained the desk's pin: {desk}"
    );

    // A keyless read on the restored Core returns the shared
    // arrangement alone, in exactly the old shape.
    let (status, plain) = call(
        &client,
        &url,
        "GET",
        "/api/v1/arrangement",
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "keyless read on restored Core: {plain}");
    assert_eq!(plain["arrangement"]["spaces"]["4"]["quiet"], true);
    assert!(
        plain["arrangement"]["spaces"].get("9").is_none(),
        "no device key reads the shared truth: {plain}"
    );
    assert!(
        plain.get("shared").is_none(),
        "the old shape carries no shared key"
    );
    assert!(
        plain.get("device").is_none(),
        "the old shape carries no device key"
    );

    // A second device on the restored Core has no copy and
    // reads the shared truth whole.
    let (status, phone) = call(
        &client,
        &url,
        "GET",
        "/api/v1/arrangement?device=lab-phone",
        Some(&session),
        None,
    )
    .await;
    assert_eq!(status, 200, "second device read on restored Core: {phone}");
    assert_eq!(phone["device"]["copy"], Value::Null);
    assert_eq!(phone["arrangement"]["spaces"]["4"]["quiet"], true);
    assert!(
        phone["arrangement"]["spaces"].get("9").is_none(),
        "a second device reads the shared truth: {phone}"
    );

    handle.stop().await.expect("stop Core B");
}
