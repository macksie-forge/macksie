//! Run #9 close-out soak: 30 minutes of mixed member + abusive traffic
//! against a lab Core built from the merged tree. Zero 5xx and zero
//! connection errors are the pass bar; every response is counted and
//! classified, and any status that does not match its expectation is
//! sampled for the report. Duration override: RUN9_SOAK_SECONDS.

use macksie_core::accounts;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PASSWORD: &str = "correct horse battery staple";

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

fn seed_member(dir: &Path, name: &str, now: u64) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
        .expect("begin activation");
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
    store
        .complete_activation(
            &ticket,
            PASSWORD,
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
}

async fn boot(dir: &Path) -> (String, macksie_core::CoreHandle) {
    let port = free_port().await;
    // The shelves must be lit (roots configured + standing) or the
    // upload road refuses 400 — the http_library harness shape.
    let pictures = dir.join("shelf-pictures");
    let files = dir.join("shelf-files");
    let music = dir.join("shelf-music");
    for shelf in [&pictures, &files, &music] {
        std::fs::create_dir_all(shelf).expect("shelf dir");
    }
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        // The Library shelves belong to the node's owner member (audit
        // F1): naming knight here makes his uploads the success case
        // and dame's the designed 403.
        "backup_member_name": "knight",
        "library_pictures_dir": pictures.to_string_lossy(),
        "library_files_dir": files.to_string_lossy(),
        "library_music_dir": music.to_string_lossy(),
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(response) = client.get(format!("{url}/health")).send().await {
            if response.status() == 200 {
                break;
            }
        }
        assert!(Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    (url, handle)
}

async fn login(client: &reqwest::Client, base: &str, name: &str) -> String {
    let response = client
        .post(format!("{base}/api/v1/accounts/login"))
        .json(&json!({ "username": name, "password": PASSWORD }))
        .send()
        .await
        .expect("login request");
    assert_eq!(response.status().as_u16(), 200, "login for {name}");
    let body: Value = response.json().await.expect("login json");
    body.get("access_token")
        .or_else(|| body.get("token"))
        .and_then(|v| v.as_str())
        .expect("login token")
        .to_string()
}

#[derive(Default)]
struct Counters {
    total: AtomicU64,
    ok: AtomicU64,
    server_err: AtomicU64,
    conn_err: AtomicU64,
    unexpected: AtomicU64,
    samples: Mutex<Vec<String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Success,
    ClientError,
}

impl Counters {
    fn record(&self, expect: Expect, path: &str, status: Option<u16>) {
        self.total.fetch_add(1, Ordering::Relaxed);
        match status {
            None => {
                self.conn_err.fetch_add(1, Ordering::Relaxed);
                self.unexpected.fetch_add(1, Ordering::Relaxed);
                self.sample(format!("{path}: connection error"));
            }
            Some(code) if code >= 500 => {
                self.server_err.fetch_add(1, Ordering::Relaxed);
                self.unexpected.fetch_add(1, Ordering::Relaxed);
                self.sample(format!("{path}: HTTP {code}"));
            }
            Some(code) => {
                let good = match expect {
                    Expect::Success => (200..300).contains(&code),
                    Expect::ClientError => (400..500).contains(&code),
                };
                if good {
                    self.ok.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.unexpected.fetch_add(1, Ordering::Relaxed);
                    self.sample(format!("{path}: HTTP {code} (unexpected class)"));
                }
            }
        }
    }
    fn sample(&self, text: String) {
        let mut samples = self.samples.lock().expect("samples lock");
        if samples.len() < 25 {
            samples.push(text);
        }
    }
    fn snapshot(&self) -> (u64, u64, u64, u64, u64) {
        (
            self.total.load(Ordering::Relaxed),
            self.ok.load(Ordering::Relaxed),
            self.server_err.load(Ordering::Relaxed),
            self.conn_err.load(Ordering::Relaxed),
            self.unexpected.load(Ordering::Relaxed),
        )
    }
}

struct Ctx {
    client: reqwest::Client,
    base: String,
    counters: Arc<Counters>,
}

impl Ctx {
    async fn call(
        &self,
        expect: Expect,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Option<Value> {
        let mut request = match method {
            "GET" => self.client.get(format!("{}{path}", self.base)),
            _ => self.client.post(format!("{}{path}", self.base)),
        };
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        match request.send().await {
            Ok(response) => {
                let status = response.status().as_u16();
                self.counters.record(expect, path, Some(status));
                if (200..300).contains(&status) {
                    response.json::<Value>().await.ok()
                } else {
                    None
                }
            }
            Err(_) => {
                self.counters.record(expect, path, None);
                None
            }
        }
    }

    async fn upload(
        &self,
        expect: Expect,
        query: &str,
        token: Option<&str>,
        bytes: Vec<u8>,
    ) -> Option<Value> {
        let path = format!("/api/v1/library/upload?{query}");
        let mut request = self.client.post(format!("{}{path}", self.base)).body(bytes);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        match request.send().await {
            Ok(response) => {
                let status = response.status().as_u16();
                self.counters.record(expect, &path, Some(status));
                if (200..300).contains(&status) {
                    response.json::<Value>().await.ok()
                } else {
                    None
                }
            }
            Err(_) => {
                self.counters.record(expect, &path, None);
                None
            }
        }
    }
}

fn id_of(body: &Value) -> Option<String> {
    body.get("id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| {
            body.get("contact")
                .and_then(|c| c.get("id"))
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            body.get("item")
                .and_then(|c| c.get("id"))
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
}

async fn worker(
    ctx: Arc<Ctx>,
    me: String,
    my_token: String,
    other_name: String,
    foreign_contact_ids: Arc<(String, String)>,
    deadline: Instant,
    worker_no: u64,
) {
    // The contact that belongs to the OTHER member (tuple is
    // (dame's, knight's)).
    let foreign_contact_id: String = if me == "knight" {
        foreign_contact_ids.0.clone()
    } else {
        foreign_contact_ids.1.clone()
    };
    let client = &ctx.client;
    // My own planner list for the whole soak.
    let list = ctx
        .call(
            Expect::Success,
            "POST",
            "/api/v1/planner/lists",
            Some(&my_token),
            Some(json!({ "name": format!("Soak list {worker_no}"), "kind": "list" })),
        )
        .await;
    let list_id = list.as_ref().and_then(id_of).unwrap_or_default();
    let mut my_contacts: VecDeque<String> = VecDeque::new();
    let mut cycle: u64 = 0;
    let mut seq = worker_no * 1_000_000;
    while Instant::now() < deadline {
        cycle += 1;
        seq += 1;
        // --- ordinary member traffic ---
        let _ = ctx
            .call(Expect::Success, "GET", "/health", None, None)
            .await;
        let _ = ctx
            .call(
                Expect::Success,
                "GET",
                "/api/v1/accounts/me",
                Some(&my_token),
                None,
            )
            .await;
        let _ = ctx
            .call(
                Expect::Success,
                "GET",
                "/api/v1/accounts/me/backup",
                Some(&my_token),
                None,
            )
            .await;
        let _ = ctx
            .call(
                Expect::Success,
                "GET",
                "/api/v1/contacts",
                Some(&my_token),
                None,
            )
            .await;
        if let Some(created) = ctx
            .call(
                Expect::Success,
                "POST",
                "/api/v1/contacts",
                Some(&my_token),
                Some(json!({
                    "name": format!("Soak Person {seq}"),
                    "phones": ["555-0100"],
                    "emails": [format!("soak{seq}@example.com")],
                    "note": "soak fixture",
                })),
            )
            .await
        {
            if let Some(id) = id_of(&created) {
                my_contacts.push_back(id);
            }
        }
        if let Some(id) = my_contacts.front().cloned() {
            let _ = ctx
                .call(
                    Expect::Success,
                    "POST",
                    &format!("/api/v1/contacts/{id}/edit"),
                    Some(&my_token),
                    Some(json!({ "note": "edited by the soak" })),
                )
                .await;
        }
        if my_contacts.len() > 3 {
            if let Some(id) = my_contacts.pop_front() {
                let _ = ctx
                    .call(
                        Expect::Success,
                        "POST",
                        &format!("/api/v1/contacts/{id}/remove"),
                        Some(&my_token),
                        Some(json!({})),
                    )
                    .await;
            }
        }
        let _ = ctx
            .call(
                Expect::Success,
                "POST",
                "/api/v1/talk",
                Some(&my_token),
                Some(json!({ "to": other_name, "body": format!("soak hello {seq} from {me}") })),
            )
            .await;
        let _ = ctx
            .call(
                Expect::Success,
                "GET",
                "/api/v1/notifications",
                Some(&my_token),
                None,
            )
            .await;
        if !list_id.is_empty() {
            if let Some(item) = ctx
                .call(
                    Expect::Success,
                    "POST",
                    &format!("/api/v1/planner/lists/{list_id}/items"),
                    Some(&my_token),
                    Some(json!({ "words": format!("soak item {seq}") })),
                )
                .await
            {
                if let Some(item_id) = id_of(&item) {
                    let _ = ctx
                        .call(
                            Expect::Success,
                            "POST",
                            &format!("/api/v1/planner/items/{item_id}/done"),
                            Some(&my_token),
                            Some(json!({})),
                        )
                        .await;
                    let _ = ctx
                        .call(
                            Expect::Success,
                            "POST",
                            &format!("/api/v1/planner/items/{item_id}/remove"),
                            Some(&my_token),
                            Some(json!({})),
                        )
                        .await;
                }
            }
        }
        // The Library is the owner member's alone: knight's upload
        // lands; dame's is refused 403 by design (audit F1).
        let upload_expect = if me == "knight" {
            Expect::Success
        } else {
            Expect::ClientError
        };
        let _ = ctx
            .upload(
                upload_expect,
                "shelf=files&name=soak-note.txt",
                Some(&my_token),
                format!("soak words {seq} from {me}").into_bytes(),
            )
            .await;
        // --- abusive traffic, one flavour per cycle ---
        match cycle % 6 {
            0 => {
                // Read a contact that belongs to the OTHER member.
                let _ = ctx
                    .call(
                        Expect::ClientError,
                        "GET",
                        &format!("/api/v1/contacts/{}", foreign_contact_id),
                        Some(&my_token),
                        None,
                    )
                    .await;
            }
            1 => {
                // Forged sync pull: junk body, junk token.
                let _ = ctx
                    .call(
                        Expect::ClientError,
                        "POST",
                        "/api/v1/sync/pull",
                        Some("forged-token"),
                        Some(json!({ "garbage": true, "member": other_name })),
                    )
                    .await;
            }
            2 => {
                // Over-cap import batch (501 > 500).
                let many: Vec<Value> = (0..501)
                    .map(|i| json!({ "name": format!("Bulk {i}") }))
                    .collect();
                let _ = ctx
                    .call(
                        Expect::ClientError,
                        "POST",
                        "/api/v1/contacts/import",
                        Some(&my_token),
                        Some(json!({ "contacts": many })),
                    )
                    .await;
            }
            3 => {
                // A lying upload: executable bytes wearing a .jpg name.
                let mut exe = b"MZ".to_vec();
                exe.extend(std::iter::repeat(0x90u8).take(256));
                let _ = ctx
                    .upload(
                        Expect::ClientError,
                        "shelf=pictures&name=lie.jpg",
                        Some(&my_token),
                        exe,
                    )
                    .await;
            }
            4 => {
                // A bad token on a private road.
                let _ = ctx
                    .call(
                        Expect::ClientError,
                        "GET",
                        "/api/v1/contacts",
                        Some("bogus-token"),
                        None,
                    )
                    .await;
            }
            _ => {
                // Malformed JSON on the contacts road.
                let request = client
                    .post(format!("{}/api/v1/contacts", ctx.base))
                    .bearer_auth(&my_token)
                    .header("content-type", "application/json")
                    .body("{not json");
                match request.send().await {
                    Ok(response) => ctx.counters.record(
                        Expect::ClientError,
                        "/api/v1/contacts (malformed)",
                        Some(response.status().as_u16()),
                    ),
                    Err(_) => ctx.counters.record(
                        Expect::ClientError,
                        "/api/v1/contacts (malformed)",
                        None,
                    ),
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
}

async fn create_contact(client: &reqwest::Client, base: &str, token: &str, name: &str) -> String {
    let response = client
        .post(format!("{base}/api/v1/contacts"))
        .bearer_auth(token)
        .json(&json!({ "name": name, "phones": ["555-0199"] }))
        .send()
        .await
        .expect("contact create");
    assert_eq!(response.status().as_u16(), 200, "contact create status");
    let body: Value = response.json().await.expect("contact json");
    id_of(&body).expect("contact id")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "30-minute soak; run explicitly with --ignored (RUN9_SOAK_SECONDS sets the length)"]
async fn run9_soak() {
    let seconds: u64 = std::env::var("RUN9_SOAK_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1800);
    let dir: PathBuf = std::env::temp_dir().join(format!("run9-soak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("lab dir");
    let now = now_unix();
    seed_member(&dir, "knight", now);
    seed_member(&dir, "dame", now);
    let (base, _handle) = boot(&dir).await;
    let client = reqwest::Client::new();
    let knight = login(&client, &base, "knight").await;
    let dame = login(&client, &base, "dame").await;
    // One contact per member, for the cross-member abuse flavour:
    // each worker reads the OTHER member's contact and must be
    // answered like it does not stand.
    let dame_contact = create_contact(&client, &base, &dame, "Dame Own Contact").await;
    let knight_contact = create_contact(&client, &base, &knight, "Knight Own Contact").await;
    let counters = Arc::new(Counters::default());
    let ctx = Arc::new(Ctx {
        client,
        base,
        counters: counters.clone(),
    });
    let foreign = Arc::new((dame_contact, knight_contact));
    let deadline = Instant::now() + Duration::from_secs(seconds);
    // Progress printer.
    let printer_counters = counters.clone();
    let printer = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let (total, ok, server_err, conn_err, unexpected) = printer_counters.snapshot();
            eprintln!(
                "SOAK progress: total={total} ok={ok} 5xx={server_err} conn_err={conn_err} unexpected={unexpected}"
            );
            if Instant::now() >= deadline {
                break;
            }
        }
    });
    let mut workers = Vec::new();
    for w in 0..6u64 {
        let (me, token, other) = if w % 2 == 0 {
            ("knight", knight.clone(), "dame")
        } else {
            ("dame", dame.clone(), "knight")
        };
        workers.push(tokio::spawn(worker(
            ctx.clone(),
            me.to_string(),
            token,
            other.to_string(),
            foreign.clone(),
            deadline,
            w,
        )));
    }
    for worker in workers {
        let _ = worker.await;
    }
    let _ = printer.await;
    let (total, ok, server_err, conn_err, unexpected) = counters.snapshot();
    eprintln!(
        "SOAK FINAL: seconds={seconds} total={total} ok={ok} 5xx={server_err} conn_err={conn_err} unexpected={unexpected}"
    );
    for sample in counters.samples.lock().expect("samples").iter() {
        eprintln!("SOAK sample: {sample}");
    }
    assert_eq!(server_err, 0, "the soak saw 5xx responses");
    assert_eq!(conn_err, 0, "the soak saw connection errors");
    let _ = std::fs::remove_dir_all(&dir);
}
