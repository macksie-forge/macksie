//! THE BANK over HTTP (TREASURY-WALLET.md Addendum B.6/B.7): a
//! real Core, a scripted explorer on loopback, and the two faces
//! the kingdom sees — the member's view of the pot and the
//! founders' ledger. The founder's address does not exist yet;
//! the address below is the BIP-docs example, a public fixture,
//! and the production config is never touched.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

const ADDR: &str = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// The same UTC civil-date conversion the ledger uses, restated
/// here so the expectation is computed, not copied.
fn date_string(unix_seconds: u64) -> String {
    let z = (unix_seconds / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}")
}

// ----- a scripted explorer on loopback (the chain is not a test
// dependency; this stands where mempool.space would) -----

#[derive(Clone)]
enum Reply {
    Json(Value),
    Status(u16),
}

impl Default for Reply {
    fn default() -> Self {
        Reply::Json(Value::Null)
    }
}

#[derive(Clone, Default)]
struct Script {
    address: Arc<Mutex<Reply>>,
    price: Arc<Mutex<Reply>>,
    hits: Arc<AtomicUsize>,
}

fn esplora(funded: u64, spent: u64, mempool_funded: u64) -> Value {
    json!({
        "address": ADDR,
        "chain_stats": {
            "funded_txo_count": 3, "funded_txo_sum": funded,
            "spent_txo_count": 1, "spent_txo_sum": spent, "tx_count": 3
        },
        "mempool_stats": {
            "funded_txo_count": 1, "funded_txo_sum": mempool_funded,
            "spent_txo_count": 0, "spent_txo_sum": 0, "tx_count": 1
        }
    })
}

fn good_script() -> Script {
    let script = Script::default();
    *script.address.lock().unwrap() = Reply::Json(esplora(6000, 1000, 2500));
    *script.price.lock().unwrap() = Reply::Json(json!({ "USD": 60_000 }));
    script
}

async fn start_stub(script: Script) -> String {
    use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
    async fn address(
        State(script): State<Script>,
    ) -> (StatusCode, Json<Value>) {
        script.hits.fetch_add(1, Ordering::SeqCst);
        match &*script.address.lock().unwrap() {
            Reply::Json(value) => (StatusCode::OK, Json(value.clone())),
            Reply::Status(code) => (
                StatusCode::from_u16(*code).expect("status"),
                Json(Value::Null),
            ),
        }
    }
    async fn price(State(script): State<Script>) -> (StatusCode, Json<Value>) {
        script.hits.fetch_add(1, Ordering::SeqCst);
        match &*script.price.lock().unwrap() {
            Reply::Json(value) => (StatusCode::OK, Json(value.clone())),
            Reply::Status(code) => (
                StatusCode::from_u16(*code).expect("status"),
                Json(Value::Null),
            ),
        }
    }
    let app = Router::new()
        .route("/api/address/{addr}", get(address))
        .route("/api/v1/prices", get(price))
        .with_state(script);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let port = listener.local_addr().expect("stub address").port();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    format!("http://127.0.0.1:{port}")
}

// ----- boot -----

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

/// Boots a Core in `dir` with a caller-written core.json (the
/// shared harness writes its own fixed config, and the Bank's
/// fields are this test's whole subject).
async fn spawn_core(dir: &Path, bank_fields: Value) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    for (key, value) in bank_fields.as_object().expect("bank fields") {
        config[key] = value.clone();
    }
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    }
}

/// Seeds a member through the real door machinery, in-process,
/// and returns the issued access token.
fn seed_member(dir: &Path, name: &str, founding: bool, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    if founding {
        store.mark_founding(name, now).expect("mark founding");
    }
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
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

async fn wait_for_view(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let response = client
            .get(format!("{base}/api/v1/bank"))
            .bearer_auth(token)
            .send()
            .await
            .expect("view request");
        assert_eq!(response.status(), 200);
        let view: Value = response.json().await.expect("view json");
        if ready(&view) {
            return view;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the view never became ready: {view}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

// ----- the tests -----

#[tokio::test]
async fn the_bank_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();

    // Yesterday's last reading stands in the cache before boot:
    // the watcher's first poll of the new day must close it into
    // the ledger before the new reading replaces it.
    let cache = json!({
        "balance_sats": 4000,
        "incoming_sats": 0,
        "gifts": 2,
        "usd": 60_000.0,
        "usd_stale": false,
        "fetched_at": now - 86_400,
        "source": "127.0.0.1"
    });
    std::fs::write(dir.path().join("bank-cache.json"), cache.to_string())
        .expect("seed cache");

    let knight = seed_member(dir.path(), "knight", true, now);
    let mabel = seed_member(dir.path(), "mabel", false, now);

    let script = good_script();
    let base = start_stub(script.clone()).await;
    let core = spawn_core(
        dir.path(),
        json!({
            "bank_address": ADDR,
            "bank_primary_base": base,
            "bank_fallback_base": base,
            "bank_poll_seconds": 1
        }),
    )
    .await;
    let client = reqwest::Client::new();

    // No token, no view.
    let response = client
        .get(format!("{}/api/v1/bank", core.url))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 401);

    // The fixture reading lands; yesterday closed behind it.
    let view = wait_for_view(&client, &core.url, &mabel, |view| {
        view["balance_sats"] == 5000
    })
    .await;
    assert_eq!(view["incoming_sats"], 2500);
    assert_eq!(view["gifts"], 3);
    assert!((view["usd_value"].as_f64().expect("value") - 3.0).abs() < 1e-9);
    assert_eq!(view["accrual_days"], 1, "the seeded day closed on the first poll");
    assert_eq!(view["multisig_due"], false);

    // The ledger: a plain member is refused; the founder reads
    // the closed day.
    let response = client
        .get(format!("{}/api/v1/bank/accrual", core.url))
        .bearer_auth(&mabel)
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 403);
    let response = client
        .get(format!("{}/api/v1/bank/accrual", core.url))
        .bearer_auth(&knight)
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.expect("ledger json");
    let rows = body["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["date"], date_string(now - 86_400));
    assert_eq!(rows[0]["balance_sats"], 4000);

    // A fortune arrives: the multisig latch stands in the view
    // and is held on disk.
    *script.address.lock().unwrap() = Reply::Json(esplora(25_001_000, 1000, 0));
    let view = wait_for_view(&client, &core.url, &mabel, |view| {
        view["multisig_due"] == true
    })
    .await;
    assert_eq!(view["balance_sats"], 25_000_000);
    let latches: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("bank-latches.json"))
            .expect("latches file"),
    )
    .expect("latches parse");
    assert!(latches["multisig_due"].is_object());

    // The price feed dies: the last good price stands, marked
    // stale, and the pot's figure does not move.
    *script.price.lock().unwrap() = Reply::Status(500);
    let view = wait_for_view(&client, &core.url, &mabel, |view| {
        view["usd_stale"] == true
    })
    .await;
    assert_eq!(view["balance_sats"], 25_000_000);
    assert_eq!(view["usd_price"], 60_000.0);
}

#[tokio::test]
async fn an_unset_address_stays_unlit_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let mabel = seed_member(dir.path(), "mabel", false, now);

    let script = good_script();
    let base = start_stub(script.clone()).await;
    let core = spawn_core(
        dir.path(),
        json!({
            "bank_primary_base": base,
            "bank_fallback_base": base,
            "bank_poll_seconds": 1
        }),
    )
    .await;

    tokio::time::sleep(Duration::from_millis(2_500)).await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/bank", core.url))
        .bearer_auth(&mabel)
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 200);
    let view: Value = response.json().await.expect("view json");
    assert_eq!(view, json!({ "ok": true, "configured": false }));
    assert_eq!(
        script.hits.load(Ordering::SeqCst),
        0,
        "no address planted, no fetch made — the unlit stone, exactly"
    );
}
