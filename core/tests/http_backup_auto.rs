//! AUTOMATIC MEMBER BACKUP PROOF (run 9, lane D): the sweep runs a
//! member's backup with NO member action — the test drives
//! `backup_sweep_pass` at explicit moments the way the planner
//! sweep tests drive theirs, against a standing lab holder. Three
//! things are proven:
//!
//! 1. A backup completes on its own (setup + pairing exist, the
//!    member never calls run), and the member's own status road
//!    speaks it: last run, next run, bytes today, holder current.
//! 2. The holder's stored copy is ciphertext: no held byte string
//!    contains the member's plaintext, the stored chunk differs
//!    from the plaintext, and the holder holds no backup key.
//! 3. The daily trickle cap is honored: a world bigger than the
//!    day's cap copies only up to the cap and reports itself
//!    incomplete-but-progressing, then completes on a later day's
//!    sweep (the ledger resets with the day; held chunks are
//!    never resent).
//!
//! Lab accounts only; temp state only; the live node is never
//! touched.

use macksie_core::{accounts, member_backup};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

const MEMBER: &str = "autolab";
const OTHER: &str = "otherautolab";
const PASSWORD: &str = "correct horse battery";
const SECRET_WORDS: &str = "the-automatic-backup-secret-diary-entry-9f3k";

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

struct LabHolder {
    _dir: TempDir,
    path: PathBuf,
    address: String,
    token: String,
}

async fn stand_holder() -> LabHolder {
    let dir = TempDir::new().expect("holder tempdir");
    let path = dir.path().to_path_buf();
    let token = member_backup::pair_member(Some(&path), MEMBER).expect("pair member");
    let _ = member_backup::pair_member(Some(&path), OTHER).expect("pair other");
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
    }
}

/// A member state dir with an identity, one plain diary file, and
/// backup set up + paired — but NO run ever made by hand.
fn make_member(holder: &LabHolder, extra: &[(&str, Vec<u8>)], config_extra: Value) -> TempDir {
    let dir = TempDir::new().expect("member tempdir");
    let state = dir.path().to_path_buf();
    macksie_core::identity::load_identity(Some(&state)).expect("identity");
    std::fs::write(state.join("diary.txt"), SECRET_WORDS).expect("diary");
    for (name, bytes) in extra {
        std::fs::write(state.join(name), bytes).expect("extra file");
    }
    let mut config = json!({ "backup_member_name": MEMBER });
    if let (Some(base), Some(extra_obj)) = (config.as_object_mut(), config_extra.as_object()) {
        for (key, value) in extra_obj {
            base.insert(key.clone(), value.clone());
        }
    }
    std::fs::write(state.join("core.json"), config.to_string()).expect("member config");
    member_backup::setup_backup(Some(&state), false)
        .expect("setup backup")
        .expect("a recovery code on first setup");
    member_backup::set_holder(Some(&state), &holder.address, &holder.token).expect("set holder");
    dir
}

fn held_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read held dir") {
            let entry = entry.expect("held entry");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out
}

#[tokio::test]
async fn automatic_backup_completes_without_member_action_and_holder_holds_only_ciphertext() {
    let holder = stand_holder().await;
    let member_dir = make_member(&holder, &[], json!({}));
    let state = member_dir.path().to_path_buf();
    let t0 = now_unix();

    // Not due twice in a row: the first pass runs (a member who
    // has never run is due at once), the second — a minute later,
    // well inside the daily interval — does nothing.
    let report = member_backup::backup_sweep_pass(Some(&state), t0)
        .expect("first sweep pass")
        .expect("the first pass must run the backup on its own");
    assert!(
        report.complete,
        "the small lab world fits the trickle: {report:?}"
    );
    assert!(report.bytes_sent > 0, "bytes actually moved: {report:?}");
    let again = member_backup::backup_sweep_pass(Some(&state), t0 + 60).expect("second pass");
    assert!(again.is_none(), "not due yet — no second run: {again:?}");

    // The member's own status road speaks the standing.
    let status = member_backup::backup_status(Some(&state), t0 + 60).expect("status");
    assert_eq!(status.member, MEMBER);
    assert!(status.enabled);
    assert_eq!(status.last_run_at, Some(t0));
    assert_eq!(status.last_outcome, "complete");
    assert_eq!(
        status.next_due_at,
        t0 + member_backup::DEFAULT_BACKUP_INTERVAL_SECONDS,
        "the production default cadence stays daily"
    );
    assert_eq!(status.bytes_copied_today, report.bytes_sent);
    assert!(status.holder_copy_current, "the holder's copy is current");

    // The holder holds the sealed world — and cannot read it.
    let held = member_backup::list_held(Some(&holder.path)).expect("list held");
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].0, MEMBER);
    assert_eq!(held[0].1, 1, "exactly one snapshot held");
    let held_root = holder.path.join("held-backups").join(MEMBER);
    let files = held_files(&held_root);
    assert!(!files.is_empty(), "the holder stores something");
    for file in &files {
        let bytes = std::fs::read(file).expect("held bytes");
        assert!(
            !bytes
                .windows(SECRET_WORDS.len())
                .any(|window| window == SECRET_WORDS.as_bytes()),
            "plaintext diary words must never appear in a held file: {}",
            file.display()
        );
        assert_ne!(
            bytes,
            SECRET_WORDS.as_bytes(),
            "a held file is never the plaintext itself"
        );
        assert_ne!(
            file.file_name().and_then(|n| n.to_str()),
            Some("backup-key"),
            "the holder never holds the member's backup key"
        );
    }
    assert!(
        !holder.path.join("backup-key").exists(),
        "no backup key anywhere in the holder's state"
    );
}

#[tokio::test]
async fn automatic_backup_honors_the_daily_cap_and_finishes_on_a_later_day() {
    let holder = stand_holder().await;
    // A world of three-plus MiB in one file (four chunks) plus the
    // small standing files; the day's cap fits roughly one chunk.
    let big: Vec<u8> = (0..(3 * 1024 * 1024 + 12345) as u32)
        .map(|i| (i.wrapping_mul(31).wrapping_add(7) % 251) as u8)
        .collect();
    let cap: u64 = 1_200_000;
    let member_dir = make_member(
        &holder,
        &[("big.bin", big)],
        json!({
            "backup_daily_limit_bytes": cap,
            "backup_interval_seconds": 60,
        }),
    );
    let state = member_dir.path().to_path_buf();
    let day = now_unix() / 86_400;
    let t0 = day * 86_400 + 3600;

    // Day one: the sweep runs on its own and the cap cuts it
    // short — incomplete, but progressing, and never over cap.
    let first = member_backup::backup_sweep_pass(Some(&state), t0)
        .expect("day one pass")
        .expect("day one must run");
    assert!(!first.complete, "the cap must cut day one short: {first:?}");
    assert!(
        first.bytes_sent > 0,
        "day one still makes progress: {first:?}"
    );
    assert!(
        first.bytes_sent <= cap,
        "day one never sends past the cap: {} > {cap}",
        first.bytes_sent
    );
    assert!(
        first.chunks_deferred > 0,
        "the remainder is deferred: {first:?}"
    );
    let status = member_backup::backup_status(Some(&state), t0).expect("status day one");
    assert_eq!(status.last_outcome, "progressing");
    assert!(!status.holder_copy_current, "a partial copy is not current");
    assert_eq!(status.bytes_copied_today, first.bytes_sent);

    // Later days: each new day's sweep resumes (held chunks are
    // skipped, never resent) until the world lands whole.
    let mut completed = false;
    for offset in 1..=10_u64 {
        let t = t0 + offset * 86_400;
        let report = member_backup::backup_sweep_pass(Some(&state), t)
            .expect("later day pass")
            .expect("each new day is due again");
        if report.complete {
            completed = true;
            break;
        }
        assert_eq!(
            member_backup::backup_status(Some(&state), t)
                .expect("status")
                .last_outcome,
            "progressing"
        );
    }
    assert!(completed, "the backup completes on a later day's sweep");
    let held = member_backup::list_held(Some(&holder.path)).expect("list held");
    assert_eq!(held[0].1, 1, "exactly one snapshot stands when it lands");
    let status = member_backup::backup_status(Some(&state), t0 + 86_400).expect("final status");
    assert!(status.holder_copy_current);
}

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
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

async fn boot(dir: &Path, config: Value) -> (String, macksie_core::CoreHandle) {
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let port = config["listen_port"].as_u64().expect("listen port") as u16;
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(response) = client.get(format!("{url}/health")).send().await {
            if response.status() == 200 {
                break;
            }
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    (url, handle)
}

#[tokio::test]
async fn backup_status_road_answers_only_the_signed_in_member_about_themselves() {
    let holder = stand_holder().await;
    let member_dir = make_member(&holder, &[], json!({}));
    let state = member_dir.path().to_path_buf();
    let t0 = now_unix();
    let report = member_backup::backup_sweep_pass(Some(&state), t0)
        .expect("sweep")
        .expect("the sweep runs");
    assert!(report.complete);

    // Seed both lab accounts into the (already backed-up) world
    // and boot the member's Core. (Sessions are minted fresh
    // over HTTP below — a pre-boot session does not ride the
    // restart, the same shape the restore proof uses.)
    let _ = seed_member(&state, MEMBER, t0);
    let _ = seed_member(&state, OTHER, t0);
    let port = free_port().await;
    let (url, handle) = boot(
        &state,
        json!({
            "listen_address": "127.0.0.1",
            "listen_port": port,
            "lan_enabled": false,
            "mesh_enabled": false,
            "backup_member_name": MEMBER,
            "backup_enabled": true,
            "backup_holder_address": holder.address,
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let mut login = |name: &str| {
        let url = url.clone();
        let client = client.clone();
        let name = name.to_string();
        async move {
            let response = client
                .post(format!("{url}/api/v1/accounts/login"))
                .json(&json!({ "username": name, "password": PASSWORD }))
                .send()
                .await
                .expect("login request");
            assert_eq!(response.status().as_u16(), 200, "login for {name}");
            let body: Value = response.json().await.expect("login json");
            body["access_token"]
                .as_str()
                .expect("access token")
                .to_string()
        }
    };
    let member_session = login(MEMBER).await;
    let other_session = login(OTHER).await;

    // No session: refused.
    let response = client
        .get(format!("{url}/api/v1/accounts/me/backup"))
        .send()
        .await
        .expect("anon request");
    assert_eq!(response.status().as_u16(), 401, "no session, no standing");

    // The member's own session: their standing, in plain fields.
    let response = client
        .get(format!("{url}/api/v1/accounts/me/backup"))
        .bearer_auth(&member_session)
        .send()
        .await
        .expect("member request");
    assert_eq!(response.status().as_u16(), 200);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["last_run_at"].as_u64(), Some(t0), "{body}");
    assert_eq!(body["last_outcome"], "complete", "{body}");
    assert_eq!(
        body["next_run_at"].as_u64(),
        Some(t0 + member_backup::DEFAULT_BACKUP_INTERVAL_SECONDS),
        "{body}"
    );
    assert_eq!(body["holder_copy_current"], true, "{body}");
    assert!(
        body["bytes_copied_today"].as_u64().expect("bytes today") > 0,
        "{body}"
    );
    assert_eq!(body["last_run"]["complete"], true, "{body}");

    // Another member's session reads only their OWN standing:
    // this Core's world belongs to MEMBER (backup_member_name),
    // so OTHER is told nothing of MEMBER's run — no last run, no
    // next run, no current-copy word, no bytes.
    let response = client
        .get(format!("{url}/api/v1/accounts/me/backup"))
        .bearer_auth(&other_session)
        .send()
        .await
        .expect("other request");
    assert_eq!(response.status().as_u16(), 200);
    let other_body: Value = response.json().await.expect("json");
    assert!(
        other_body["held_by"].is_null(),
        "OTHER has no holder recorded: {other_body}"
    );
    assert!(
        other_body["last_run"].is_null(),
        "MEMBER's last run is not OTHER's: {other_body}"
    );
    assert!(other_body["last_run_at"].is_null(), "{other_body}");
    assert!(other_body["next_run_at"].is_null(), "{other_body}");
    assert!(other_body["holder_copy_current"].is_null(), "{other_body}");
    assert_eq!(
        other_body["bytes_copied_today"].as_u64(),
        Some(0),
        "{other_body}"
    );

    handle.stop().await.expect("stop Core");
}
