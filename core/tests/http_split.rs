//! The Split over the wire (PROFIT-SHARING.md §5, §7.1, §8):
//! a lab Core with a stub explorer closes one pot day; the
//! Split's sweep/read catch-up divides it; a member reads their
//! counted share, any member reads the whole table, a plain
//! member is refused the raw ledger and the founder reads it —
//! and there is no road that pays anybody. Settlement stands
//! `counsel_pending` on every face. Lab accounts and a stub
//! price only; nothing here touches a real explorer, a real
//! address, or a real account.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use base64::Engine as _;
use macksie_core::{accounts, split::end_of_day_unix};
use serde_json::{Value, json};
use tempfile::TempDir;

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// The same UTC civil-date conversion the ledger uses, restated
/// here so the expectation is computed, not copied (the Bank
/// wire test's helper, kept beside it).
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

const ADDR: &str = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";

#[derive(Clone)]
enum Reply {
    Json(Value),
    // Stub-server scripting hook for HTTP-error replies; no test needs it yet.
    #[allow(dead_code)]
    Status(u16),
}

#[derive(Clone)]
struct Script {
    address: Arc<Mutex<Reply>>,
    price: Arc<Mutex<Reply>>,
}

fn esplora(funded: i64, spent: i64, mempool: i64) -> Value {
    json!({
        "address": ADDR,
        "chain_stats": {
            "funded_txo_count": 3, "funded_txo_sum": funded,
            "spent_txo_count": 1, "spent_txo_sum": spent, "tx_count": 3
        },
        "mempool_stats": {
            "funded_txo_count": 1, "funded_txo_sum": mempool,
            "spent_txo_count": 0, "spent_txo_sum": 0, "tx_count": 1
        }
    })
}

fn good_script() -> Script {
    Script {
        address: Arc::new(Mutex::new(Reply::Json(esplora(6000, 1000, 2500)))),
        price: Arc::new(Mutex::new(Reply::Json(json!({ "USD": 60_000.0 })))),
    }
}

async fn start_stub(script: Script) -> String {
    #[derive(Clone)]
    struct StubState {
        script: Script,
    }

    async fn address(
        State(state): State<StubState>,
        axum::extract::Path(_addr): axum::extract::Path<String>,
    ) -> (StatusCode, Json<Value>) {
        let _ = &_addr;
        match &*state.script.address.lock().unwrap() {
            Reply::Json(value) => (StatusCode::OK, Json(value.clone())),
            Reply::Status(code) => (
                StatusCode::from_u16(*code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(Value::Null),
            ),
        }
    }

    async fn price(State(state): State<StubState>) -> (StatusCode, Json<Value>) {
        match &*state.script.price.lock().unwrap() {
            Reply::Json(value) => (StatusCode::OK, Json(value.clone())),
            Reply::Status(code) => (
                StatusCode::from_u16(*code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(Value::Null),
            ),
        }
    }

    let app = Router::new()
        .route("/api/address/{addr}", get(address))
        .route("/api/v1/prices", get(price))
        .with_state(StubState { script });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let addr = listener.local_addr().expect("stub address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    format!("http://{addr}")
}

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
/// and returns the issued access token (the Bank wire test's
/// helper, kept beside it).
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

/// A fixture standing line (the Benevolence ledger's shape).
/// The Split reads members, amounts and close times; the
/// chain's own validity is the Benevolence suite's burden, so
/// the fixture's hash fields are plainly marked.
fn standing_line(member: &str, amount: u64, closed_at: u64) -> String {
    json!({
        "id": format!("fixture-{member}"),
        "act_id": "fixture-act",
        "member": member,
        "amount": amount,
        "band": "task",
        "role": "helper",
        "witnesses": ["knight"],
        "source": "benevolence",
        "closed_at": closed_at,
        "prev_hash": "fixture",
        "hash": "fixture",
    })
    .to_string()
}

/// Stands the fixture members' account creation before the
/// fixture day closed: the Split only divides a day among
/// members who stood before it closed (§3.2), and the wire
/// test's day is yesterday. The token records are untouched —
/// they were minted at real now and live their own 15 minutes.
fn backdate_creation(dir: &Path, created_at: u64) {
    let path = dir.join("accounts.json");
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read accounts"))
            .expect("parse accounts");
    for account in file["accounts"].as_array_mut().expect("accounts array") {
        account["created_at"] = json!(created_at);
    }
    std::fs::write(&path, file.to_string()).expect("write accounts");
}

async fn wait_for_split(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        let response = client
            .get(format!("{base}/api/v1/split"))
            .bearer_auth(token)
            .send()
            .await
            .expect("split request");
        assert_eq!(response.status(), 200);
        let view: Value = response.json().await.expect("split json");
        if ready(&view) {
            return view;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the split view never became ready: {view}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test]
async fn the_split_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let yesterday = date_string(now - 86_400);
    let yesterday_end = end_of_day_unix(&yesterday).expect("the fixture day ends");

    // Yesterday's last reading stands in the cache before boot:
    // the watcher's first poll closes it into the Bank's
    // ledger, and the Split divides that closed day.
    let cache = json!({
        "balance_sats": 4000,
        "incoming_sats": 0,
        "gifts": 2,
        "usd": 60_000.0,
        "usd_stale": false,
        "fetched_at": now - 86_400,
        "source": "127.0.0.1"
    });
    std::fs::write(dir.path().join("bank-cache.json"), cache.to_string()).expect("seed cache");

    // Witnessed Standing, closed before the day did: knight 9,
    // dame 3 — weights 3:1 across the Standing pool.
    std::fs::write(
        dir.path().join("standing.jsonl"),
        format!(
            "{}\n{}\n",
            standing_line("knight", 9, yesterday_end - 3_600),
            standing_line("dame", 3, yesterday_end - 3_600)
        ),
    )
    .expect("standing fixture");

    let knight = seed_member(dir.path(), "knight", true, now);
    let dame = seed_member(dir.path(), "dame", false, now);
    backdate_creation(dir.path(), yesterday_end - 7_200);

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

    // No token, no view — on any of the three roads.
    for path in [
        "/api/v1/split",
        "/api/v1/split/table",
        "/api/v1/split/ledger",
    ] {
        let response = client
            .get(format!("{}{path}", core.url))
            .send()
            .await
            .expect("request");
        assert_eq!(response.status(), 401, "{path} refuses the tokenless");
    }

    // And no road pays: the Split has no write road at all.
    let response = client
        .post(format!("{}/api/v1/split", core.url))
        .bearer_auth(&dame)
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 405, "no POST road exists on the Split");

    // The day divides: 4,000 sats in at $60,000 — founder 400,
    // commons 800, members 2,800; citizenship 933 → 466 each
    // (932 counted, 1 folds to Standing); Standing pool 1,868
    // at 9:3 → knight 1,401, dame 467; residual 0.
    let view = wait_for_split(&client, &core.url, &dame, |view| {
        view["totals"]["days_divided"] == 1
    })
    .await;
    assert_eq!(view["settlement"]["status"], "counsel_pending");
    assert!(
        view["settlement"]["words"]
            .as_str()
            .expect("the boundary words")
            .contains("No money moves yet")
    );
    assert_eq!(view["rule"]["era_now"], "two");
    assert_eq!(view["rule"]["eras"][0]["founder_pct"], 10.0);
    assert_eq!(view["rule"]["eras"][2]["founder_pct"], 3.0);
    assert_eq!(view["totals"]["inflow_sats"], 4000);
    assert_eq!(view["totals"]["founder_sats"], 400);
    assert_eq!(view["totals"]["commons_sats"], 800);
    assert_eq!(view["totals"]["members_sats"], 2800);
    assert_eq!(view["totals"]["residual_sats"], 0);
    assert_eq!(view["commons"]["target_usd"], 176.55);
    assert_eq!(view["commons"]["reserve_sats"], 800);
    let mine = &view["mine"];
    assert_eq!(mine["member"], "dame");
    assert_eq!(mine["citizenship_sats"], 466);
    assert_eq!(mine["standing_sats"], 467);
    assert_eq!(mine["total_sats"], 933);
    assert_eq!(mine["status"], "ready_lightning");
    assert_eq!(mine["days"], 1);

    // The whole table, from any member's seat, folds the same.
    let response = client
        .get(format!("{}/api/v1/split/table", core.url))
        .bearer_auth(&dame)
        .send()
        .await
        .expect("table request");
    assert_eq!(response.status(), 200);
    let table: Value = response.json().await.expect("table json");
    assert_eq!(table["settlement_status"], "counsel_pending");
    assert_eq!(table["days_divided"], 1);
    assert_eq!(table["members_sats"], 2800);
    assert_eq!(
        table["inflow_by_stream"],
        Value::Null,
        "streams are not invented"
    );
    let members = table["members"].as_array().expect("member lines");
    let knight_line = members
        .iter()
        .find(|line| line["member"] == "knight")
        .expect("the knight's line");
    assert_eq!(knight_line["total_sats"], 466 + 1401);
    assert_eq!(knight_line["payment_hash"], Value::Null, "nothing was paid");
    assert_eq!(table["residual_sats"], 0);

    // The raw books: a plain member is refused; the founder
    // reads them, and the chain verifies.
    let response = client
        .get(format!("{}/api/v1/split/ledger", core.url))
        .bearer_auth(&dame)
        .send()
        .await
        .expect("ledger request");
    assert_eq!(response.status(), 403);
    let response = client
        .get(format!("{}/api/v1/split/ledger", core.url))
        .bearer_auth(&knight)
        .send()
        .await
        .expect("ledger request");
    assert_eq!(response.status(), 200);
    let ledger: Value = response.json().await.expect("ledger json");
    assert_eq!(ledger["chain_ok"], true);
    assert_eq!(ledger["commons_chain_ok"], true);
    let records = ledger["records"].as_array().expect("records");
    assert!(
        records
            .iter()
            .any(|record| record["kind"] == "day" && record["date"] == yesterday),
        "the divided day stands in the books"
    );

    // The books stand on disk, beside the Bank's.
    let accrual = std::fs::read_to_string(dir.path().join("split-accrual.jsonl"))
        .expect("the split ledger stands on disk");
    assert!(accrual.contains(&yesterday));
    assert!(dir.path().join("commons-ledger.jsonl").exists());
    assert!(
        dir.path().join("split.json").exists(),
        "the Charter text stands"
    );
}

#[tokio::test]
async fn an_unlit_bank_leaves_the_split_honestly_empty() {
    // No address planted: the Bank never reads, no day ever
    // closes, and the Split's faces say exactly that — zero
    // days, zero sats, and the boundary in plain words.
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let mabel = seed_member(dir.path(), "mabel", false, now);
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();

    let response = client
        .get(format!("{}/api/v1/split", core.url))
        .bearer_auth(&mabel)
        .send()
        .await
        .expect("split request");
    assert_eq!(response.status(), 200);
    let view: Value = response.json().await.expect("split json");
    assert_eq!(view["totals"]["days_divided"], 0);
    assert_eq!(view["totals"]["inflow_sats"], 0);
    assert_eq!(view["mine"]["total_sats"], 0);
    assert_eq!(view["settlement"]["status"], "counsel_pending");
    assert!(
        view["settlement"]["words"]
            .as_str()
            .expect("the boundary words")
            .contains("No money moves yet"),
        "the boundary stands on the face in plain words"
    );
    assert!(
        !dir.path().join("split-accrual.jsonl").exists(),
        "no day divided, no ledger written"
    );
}
