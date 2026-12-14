//! Shared helpers for Sentry's real-ffmpeg integration tests: a real
//! Core in a tempdir, member sessions, and the synthetic camera
//! (scripts/sentry-synth/synth_camera.py — no hardware, loopback only).
#![allow(dead_code)]

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// True when this machine can run the real-ffmpeg tests.
pub fn have_tools() -> bool {
    let ok = |program: &str, arg: &str| {
        Command::new(program)
            .arg(arg)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    let have = ok("ffmpeg", "-version") && ok("python3", "--version");
    if !have {
        eprintln!("SKIPPED: ffmpeg/python3 not on this machine");
    }
    have
}

/// The synthetic camera process. Killed on drop.
pub struct Synth {
    child: Child,
    pub port: u16,
}

impl Synth {
    pub fn spawn(mode: &str, auth: Option<&str>) -> Synth {
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../scripts/sentry-synth/synth_camera.py"
        );
        let mut command = Command::new("python3");
        command.args(["-I", script, "--mode", mode, "--port", "0"]);
        if let Some(auth) = auth {
            command.args(["--auth", auth]);
        }
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn the synthetic camera");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("stdout"))
            .read_line(&mut line)
            .expect("synth port line");
        let port = line
            .trim()
            .strip_prefix("PORT=")
            .and_then(|p| p.parse().ok())
            .unwrap_or_else(|| panic!("synth said {line:?}"));
        Synth { child, port }
    }

    pub fn rtsp(&self, path: &str) -> String {
        format!("rtsp://127.0.0.1:{}/{path}", self.port)
    }
    pub fn http(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{path}", self.port)
    }
}

impl Drop for Synth {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Pids of live processes whose command line contains `needle`
/// (this test's own process excluded).
pub fn pids_with(needle: &str) -> Vec<u32> {
    let me = std::process::id();
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(pid) = entry.file_name().to_string_lossy().parse::<u32>().ok() else {
                continue;
            };
            if pid == me {
                continue;
            }
            if let Ok(bytes) = std::fs::read(entry.path().join("cmdline"))
                && String::from_utf8_lossy(&bytes).contains(needle)
                && !String::from_utf8_lossy(&bytes).contains("synth_camera.py")
            {
                found.push(pid);
            }
        }
    }
    found
}

pub struct RunningCore {
    pub url: String,
    pub handle: Option<macksie_core::CoreHandle>,
}

impl RunningCore {
    pub async fn stop(mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop().await.expect("stop Core");
        }
    }
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

pub async fn spawn_core(dir: &Path) -> RunningCore {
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
        handle: Some(handle),
    };
    let client = reqwest::Client::new();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await
            && response.status() == 200
        {
            break;
        }
        assert!(Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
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
        .expect("complete activation")
        .access_token
}

pub fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

pub fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    activate(&store, name, &invite.code, now)
}

pub async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        "PATCH" => client.patch(format!("{base}{path}")),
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
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

/// Add a camera (starts OFF) and return its id.
pub async fn add_camera(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    name: &str,
    url: &str,
    extra: Value,
) -> String {
    let mut body = json!({"name": name, "rtsp_url": url});
    if let (Value::Object(b), Value::Object(e)) = (&mut body, extra) {
        b.extend(e);
    }
    let (status, added) = call(
        client,
        base,
        "POST",
        "/api/v1/sentry/cameras",
        Some(token),
        Some(body),
    )
    .await;
    assert_eq!(status, 200, "add: {added}");
    assert_eq!(added["camera"]["watching"], false, "an add starts OFF");
    added["camera"]["id"].as_str().expect("id").to_string()
}

pub async fn watch(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    id: &str,
    on: bool,
) -> (u16, Value) {
    call(
        client,
        base,
        "POST",
        &format!("/api/v1/sentry/cameras/{id}/watch"),
        Some(token),
        Some(json!({ "on": on })),
    )
    .await
}

/// The camera's ingest word from the list road.
pub async fn state_of(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    id: &str,
) -> (String, Value) {
    let (_, list) = call(
        client,
        base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(token),
        None,
    )
    .await;
    let camera = list["cameras"]
        .as_array()
        .and_then(|c| c.iter().find(|c| c["id"] == id))
        .cloned()
        .unwrap_or(Value::Null);
    (
        camera["state"].as_str().unwrap_or("?").to_string(),
        camera["problem"].clone(),
    )
}

pub async fn wait_state(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    id: &str,
    want: &str,
    secs: u64,
) -> Value {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let (state, problem) = state_of(client, base, token, id).await;
        if state == want {
            return problem;
        }
        assert!(
            Instant::now() < deadline,
            "camera never reached {want:?}; last {state:?} {problem}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

pub async fn wait_until(secs: u64, what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Another device's session for an existing member (before the Core starts).
pub fn extra_session(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store
        .login(name, "correct horse battery", "test-device", now)
        .expect("second device login")
        .access_token
}
