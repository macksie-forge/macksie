//! THE PAPERS over HTTP (MEETINGS-AND-WORK.md §4.2, slice W2):
//! one Core on the wire walking a private paper through its
//! grant, the grant read, the edit, and the revoke — then an
//! agreement through both parties' real device-key signatures,
//! the refusals (a third member, an unregistered key, a
//! signature over a different hash, a second signature), and
//! the verify road — and the family refusal on the papers
//! roads. Lab accounts only; temp state only.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use macksie_core::accounts;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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

// Two lab device keypairs (throwaway, generated for this suite).
const KEY1_PKCS8: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL";
const KEY1_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
const KEY2_PKCS8: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgMe7XgcEniYF2JoKSWCuK1gbcwB2qM6t53aLwxbiyiDChRANCAATvp1NpweWhrJO/hOl3W2btSrLK7QVhFSvN/nYGnQIIgUDe4spCqxnz0l85G1FR6r0e/VSZNBA6UFwmGKm/t1Si";
const KEY2_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE76dTacHloayTv4Tpd1tm7Uqyyu0FYRUrzf52Bp0CCIFA3uLKQqsZ89JfORtRUeq9Hv1UmTQQOlBcJhipv7dUog==";

/// Sign the 32 raw bytes of a text hash with a lab key — the
/// exact bytes an agreement's signature stands on.
fn sign_hash(pkcs8_b64: &str, text: &str) -> String {
    let pkcs8 = STANDARD.decode(pkcs8_b64).expect("pkcs8");
    let rng = SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng)
        .expect("keypair");
    let digest = Sha256::digest(text.as_bytes());
    let signature = pair.sign(&rng, &digest).expect("sign");
    STANDARD.encode(signature.as_ref())
}

fn text_hash_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// A third real keypair, generated in the test and registered
/// to no one: its signatures must refuse as unregistered.
fn unregistered_key() -> (String, String) {
    const SPKI_HEADER: [u8; 26] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08,
        0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    ];
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
        .expect("generate pkcs8");
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
        .expect("keypair");
    let mut spki = SPKI_HEADER.to_vec();
    spki.extend_from_slice(pair.public_key().as_ref());
    (STANDARD.encode(pkcs8.as_ref()), STANDARD.encode(spki))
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
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await {
            if response.status() == 200 {
                break;
            }
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn activate_with_key(
    store: &accounts::AccountsStore,
    name: &str,
    code: &str,
    spki: &str,
    now: u64,
) -> String {
    let ticket = store
        .begin_activation(name, code, now)
        .expect("begin activation");
    let session = store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            spki,
            None,
            now,
        )
        .expect("complete activation");
    session.access_token
}

fn seed_founder(dir: &Path, name: &str, spki: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate_with_key(&store, name, &code, spki, now)
}

fn seed_invitee(dir: &Path, inviter: &str, name: &str, spki: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store.issue_invite(inviter, name, now).expect("issue invite");
    activate_with_key(&store, name, &invite.code, spki, now)
}

fn seed_family(dir: &Path, name: &str, spki: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.set_family(name, true, now).expect("mark family");
    let code = store.issue_code(name, now).expect("issue code");
    activate_with_key(&store, name, &code, spki, now)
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

#[tokio::test]
async fn papers_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", KEY1_SPKI, now);
    let dame = seed_invitee(dir.path(), "knight", "dame", KEY2_SPKI, now);
    let sage = seed_invitee(dir.path(), "knight", "sage", KEY1_SPKI, now);
    let kid = seed_family(dir.path(), "kid", KEY1_SPKI, now);

    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // No token: the member-session check refuses first.
    let (status, _) = call(&client, base, "GET", "/api/v1/papers", None, None).await;
    assert_eq!(status, 401);

    // Knight makes a private paper. It is his alone.
    let (status, paper) = call(
        &client,
        base,
        "POST",
        "/api/v1/papers",
        Some(&knight),
        Some(json!({ "title": "The deed", "text": "The house on the farm road." })),
    )
    .await;
    assert_eq!(status, 200, "create private: {paper}");
    let deed_id = paper["id"].as_str().expect("paper id").to_string();
    assert_eq!(paper["kind"], "private");
    assert_eq!(paper["other"], Value::Null);
    assert_eq!(paper["text_hash"], text_hash_hex("The house on the farm road."));
    assert_eq!(paper["signed"], false);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{deed_id}"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 404, "ungranted detail is the no-oracle answer");

    // The grant: knight grants dame seven days. Her list holds
    // the paper, marked granted; the grant list itself stands
    // only in the owner's view.
    let (status, granted) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{deed_id}/grant"),
        Some(&knight),
        Some(json!({ "member": "dame", "days": 7 })),
    )
    .await;
    assert_eq!(status, 200, "grant: {granted}");
    assert_eq!(granted["grants"][0]["member"], "dame");
    let (status, list) = call(&client, base, "GET", "/api/v1/papers", Some(&dame), None).await;
    assert_eq!(status, 200);
    let mine = list["papers"].as_array().unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0]["id"], deed_id);
    assert_eq!(mine[0]["granted"], true);
    assert_eq!(mine[0]["grants"], Value::Null);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{deed_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a grant to dame opens nothing for sage");

    // A grant to a member who does not stand refuses plainly,
    // and so does a span outside 1 to 365 days.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{deed_id}/grant"),
        Some(&knight),
        Some(json!({ "member": "nobody", "days": 7 })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "No member named 'nobody' stands in this house."
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{deed_id}/grant"),
        Some(&knight),
        Some(json!({ "member": "dame", "days": 366 })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "A grant is for 1 to 365 days.");

    // The owner edits the words; the grantee reads the new
    // words under the new hash.
    let (status, edited) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{deed_id}/edit"),
        Some(&knight),
        Some(json!({ "text": "The house and the barn on the farm road." })),
    )
    .await;
    assert_eq!(status, 200, "edit: {edited}");
    assert_eq!(
        edited["text_hash"],
        text_hash_hex("The house and the barn on the farm road.")
    );
    let (status, read) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{deed_id}"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(read["text"], "The house and the barn on the farm road.");

    // The revoke ends the grant now.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{deed_id}/revoke-grant"),
        Some(&knight),
        Some(json!({ "member": "dame" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{deed_id}"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 404, "a revoked grant reads as no grant");

    // An agreement: knight makes it with dame. A self-agreement
    // and an agreement with a member who does not stand refuse.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/papers/agreements",
        Some(&knight),
        Some(json!({ "other": "knight", "title": "Terms", "text": "Words." })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "An agreement is between two different members."
    );
    let terms = "Knight lends Dame the cart until spring.";
    let (status, agreement) = call(
        &client,
        base,
        "POST",
        "/api/v1/papers/agreements",
        Some(&knight),
        Some(json!({ "other": "dame", "title": "The cart", "text": terms })),
    )
    .await;
    assert_eq!(status, 200, "create agreement: {agreement}");
    let agreement_id = agreement["id"].as_str().expect("agreement id").to_string();
    assert_eq!(agreement["kind"], "agreement");
    assert_eq!(agreement["other"], "dame");
    assert_eq!(agreement["text_hash"], text_hash_hex(terms));
    assert_eq!(agreement["signed"], false);

    // Its words cannot change, and it cannot be granted.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/edit"),
        Some(&dame),
        Some(json!({ "text": "Changed words." })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "An agreement's words cannot change. They were fixed when the agreement was made."
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/grant"),
        Some(&knight),
        Some(json!({ "member": "sage", "days": 7 })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "An agreement is read by its two people. It cannot be granted."
    );

    // Signing refusals first: a third member (no-oracle), an
    // unregistered real key, and the right key over a wrong hash.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&sage),
        Some(json!({ "pubkey": KEY1_SPKI, "signature": sign_hash(KEY1_PKCS8, terms) })),
    )
    .await;
    assert_eq!(status, 404, "a third member's sign is the no-oracle answer");
    let (stranger_pkcs8, stranger_spki) = unregistered_key();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&knight),
        Some(json!({
            "pubkey": stranger_spki,
            "signature": sign_hash(&stranger_pkcs8, terms),
        })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "That key is not one of your live device keys."
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&knight),
        Some(json!({
            "pubkey": KEY1_SPKI,
            "signature": sign_hash(KEY1_PKCS8, "Different words entirely."),
        })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "That signature does not read true.");

    // Knight signs truly: one signature, the paper still open.
    let (status, signed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&knight),
        Some(json!({
            "pubkey": KEY1_SPKI,
            "signature": sign_hash(KEY1_PKCS8, terms),
        })),
    )
    .await;
    assert_eq!(status, 200, "knight signs: {signed}");
    assert_eq!(signed["signatures"].as_array().unwrap().len(), 1);
    assert_eq!(signed["signatures"][0]["signer"], "knight");
    assert_eq!(signed["signatures"][0]["pubkey"], KEY1_SPKI);
    assert_eq!(signed["signed"], false);

    // A second signature from the same party refuses plainly.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&knight),
        Some(json!({
            "pubkey": KEY1_SPKI,
            "signature": sign_hash(KEY1_PKCS8, terms),
        })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "You have already signed this paper.");

    // Dame signs: the agreement stands signed.
    let (status, signed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/papers/{agreement_id}/sign"),
        Some(&dame),
        Some(json!({
            "pubkey": KEY2_SPKI,
            "signature": sign_hash(KEY2_PKCS8, terms),
        })),
    )
    .await;
    assert_eq!(status, 200, "dame signs: {signed}");
    assert_eq!(signed["signed"], true);
    assert_eq!(signed["signatures"].as_array().unwrap().len(), 2);

    // Verify: a third member gets the no-oracle answer; a party
    // gets the hash standing true and both signatures true.
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{agreement_id}/verify"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "verify is for the two parties only");
    let (status, report) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{agreement_id}/verify"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "verify: {report}");
    assert_eq!(report["text_hash"], text_hash_hex(terms));
    assert_eq!(report["hash_matches"], true);
    let checks = report["signatures"].as_array().unwrap();
    assert_eq!(checks.len(), 2);
    assert!(checks.iter().all(|check| check["verifies"] == true));
    assert_eq!(checks[0]["signer"], "knight");
    assert_eq!(checks[1]["signer"], "dame");

    // The family gate: a family account has no Papers — not to
    // write, not to read, not to agree, not to sign.
    for (method, path, body) in [
        ("GET", "/api/v1/papers".to_string(), None),
        (
            "POST",
            "/api/v1/papers".to_string(),
            Some(json!({ "title": "Mine", "text": "Words." })),
        ),
        (
            "POST",
            "/api/v1/papers/agreements".to_string(),
            Some(json!({ "other": "knight", "title": "Terms", "text": "Words." })),
        ),
        ("GET", format!("/api/v1/papers/{deed_id}"), None),
        (
            "POST",
            format!("/api/v1/papers/{agreement_id}/sign"),
            Some(json!({ "pubkey": KEY1_SPKI, "signature": "AAAA" })),
        ),
        (
            "GET",
            format!("/api/v1/papers/{agreement_id}/verify"),
            None,
        ),
    ] {
        let (status, answer) = call(&client, base, method, &path, Some(&kid), body).await;
        assert_eq!(status, 403, "{method} {path}: {answer}");
        assert_eq!(
            answer["error"],
            "A family member cannot use the Papers. The family version has no Papers.",
            "{method} {path}"
        );
    }

    // The file on disk: papers.json, owner-only.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("papers.json"))
            .expect("papers.json")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
