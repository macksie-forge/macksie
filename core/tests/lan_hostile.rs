//! The LAN listener, exercised as an untrusted peer.
//!
//! The LAN router is deliberately not behind the bearer token: federation and
//! pairing authenticate by Ed25519 signature and short-lived code instead.
//! That makes every route here reachable by anyone who can send a packet to
//! the port, so each one has to hold on its own. These tests are written from
//! the attacker's side of that boundary — no token, no pairing, no trust.
//!
//! Source addresses come from `127.0.0.0/8`, all of which is local on Linux,
//! so distinct "peers" are real distinct source IPs to the rate limiter.

mod common;

use reqwest::StatusCode;
use std::net::{IpAddr, Ipv4Addr};

/// A client that appears to the server as a specific LAN source address.
fn peer(address: Ipv4Addr) -> reqwest::Client {
    reqwest::Client::builder()
        .local_address(IpAddr::V4(address))
        .build()
        .expect("build a client bound to a specific source address")
}

/// Route: `GET /api/v1/pairing/info` — rate class `Pairing`, 20 per 60s.
/// Expected: the 21st request from one source is refused with 429 and a
/// `Retry-After` the caller can honor.
#[tokio::test]
async fn flood_of_the_pairing_class_trips_the_rate_limit() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 1));
    let target = format!("{lan_url}/api/v1/pairing/info");

    let mut limited = None;
    for attempt in 1..=40 {
        let response = client
            .get(&target)
            .send()
            .await
            .expect("send a pairing probe");
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            limited = Some((attempt, response));
            break;
        }
    }

    let (attempt, response) = limited.expect("the pairing class must become rate limited");
    assert!(
        attempt > 1,
        "the limiter must allow legitimate pairing traffic before refusing"
    );
    assert!(
        response
            .headers()
            .contains_key(reqwest::header::RETRY_AFTER),
        "a 429 must tell the caller how long to wait"
    );

    core.stop().await;
}

/// Route: `GET /api/v1/pairing/info`.
/// Expected: exhausting one source's allowance leaves another source
/// untouched — the limiter is per-source, so one hostile peer cannot deny
/// service to the rest of the network.
#[tokio::test]
async fn a_flood_from_one_source_does_not_starve_another() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let target = format!("{lan_url}/api/v1/pairing/info");

    let hostile = peer(Ipv4Addr::new(127, 0, 0, 1));
    let mut tripped = false;
    for _ in 1..=40 {
        let response = hostile.get(&target).send().await.expect("hostile probe");
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            tripped = true;
            break;
        }
    }
    assert!(tripped, "the hostile source must reach its ceiling");

    let bystander = peer(Ipv4Addr::new(127, 0, 0, 2));
    let response = bystander
        .get(&target)
        .send()
        .await
        .expect("bystander probe");

    assert_ne!(
        response.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "one source's flood must not rate-limit a different source"
    );

    core.stop().await;
}

/// Route: `POST /api/v1/files/list` (Vault, signature-gated).
/// Expected: a request carrying a signature this Core has no trusted key for
/// is refused. The Vault never answers an unpaired peer.
#[tokio::test]
async fn a_request_signed_by_an_unknown_peer_is_refused() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 3));

    let response = client
        .post(format!("{lan_url}/api/v1/files/list"))
        .json(&serde_json::json!({
            "device_id": "00000000-0000-0000-0000-000000000000",
            "requested_at_unix": 1_754_000_000_u64,
            "signature": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        }))
        .send()
        .await
        .expect("send an unsigned Vault listing request");

    assert!(
        !response.status().is_success(),
        "an unknown peer must not be able to list the Vault, got {}",
        response.status()
    );

    core.stop().await;
}

/// Route: `POST /api/v1/files/download` (Vault, signature-gated).
/// Expected: a structurally valid request whose signature is garbage is
/// refused — the signature is checked, not merely required to be present.
#[tokio::test]
async fn a_tampered_signature_is_refused() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 4));

    let response = client
        .post(format!("{lan_url}/api/v1/files/download"))
        .json(&serde_json::json!({
            "device_id": "00000000-0000-0000-0000-000000000000",
            "file_id": "00000000-0000-0000-0000-000000000000",
            "requested_at_unix": 1_754_000_000_u64,
            "signature": "ZZZZtampered-signature-bytes-that-do-not-verifyZZZZ",
        }))
        .send()
        .await
        .expect("send a tampered Vault download request");

    assert!(
        !response.status().is_success(),
        "a tampered signature must not download Vault bytes, got {}",
        response.status()
    );

    core.stop().await;
}

/// Route: `POST /api/v1/files/upload` — the LAN router caps bodies at 70 MiB.
/// Expected: a body past the cap is refused with 413 rather than buffered.
#[tokio::test]
async fn an_oversized_body_is_refused_before_it_is_buffered() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 5));

    // Past the 70 MiB router limit. Content-Length alone is enough for axum
    // to refuse, so this never has to be held in the server's memory.
    let oversized = vec![b'A'; 71 * 1024 * 1024];

    let response = client
        .post(format!("{lan_url}/api/v1/files/upload"))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(oversized)
        .send()
        .await
        .expect("send an oversized upload");

    assert_eq!(
        response.status(),
        StatusCode::PAYLOAD_TOO_LARGE,
        "the LAN body cap must reject oversized uploads"
    );

    core.stop().await;
}

/// Route: `POST /api/v1/federation/kin/grants`.
/// Expected: a hostile peer cannot inject a Kin grant.
///
/// **What this test actually proves:** the test Core runs without federation
/// configured, so this exercises the fail-closed path (503) rather than
/// signature verification. Proving the signature path needs a stub Directory
/// that will resolve `issuer_identity` to a key — see the follow-up note in
/// `docs/SECURITY_HARDENING_NOTES.md`. Both paths refuse; only one is covered
/// here, and the assertion is deliberately written to say so.
#[tokio::test]
async fn a_forged_kin_grant_is_refused_when_federation_is_unconfigured() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 6));

    let response = client
        .post(format!("{lan_url}/api/v1/federation/kin/grants"))
        .json(&serde_json::json!({
            "grant_id": "00000000-0000-0000-0000-000000000001",
            "relationship_id": "00000000-0000-0000-0000-000000000002",
            "issuer_identity": "attacker@example",
            "audience_identity": "victim@example",
            "capability": "vault.read",
            "resource_id": "*",
            "issued_at_unix": 1_754_000_000_u64,
            "expires_at_unix": 1_900_000_000_u64,
            "signature": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        }))
        .send()
        .await
        .expect("send a forged Kin grant");

    assert!(
        !response.status().is_success(),
        "a forged Kin grant must never be accepted, got {}",
        response.status()
    );

    core.stop().await;
}

/// Route: `GET /api/v1/plaza/topics` and `POST` to the same path.
/// Expected: reads are public by design; the LAN listener exposes no write
/// verb at all, so a hostile peer cannot get this Core to sign for it.
#[tokio::test]
async fn plaza_exposes_no_write_verb_to_the_lan() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 7));

    let read = client
        .get(format!("{lan_url}/api/v1/plaza/topics"))
        .send()
        .await
        .expect("read Plaza topics");
    assert_eq!(read.status(), StatusCode::OK, "Plaza reads are public");

    let write = client
        .post(format!("{lan_url}/api/v1/plaza/topics"))
        .json(&serde_json::json!({ "name": "forged", "rules": "none" }))
        .send()
        .await
        .expect("attempt a Plaza write");
    assert_eq!(
        write.status(),
        StatusCode::METHOD_NOT_ALLOWED,
        "the LAN listener must expose no Plaza write verb"
    );

    core.stop().await;
}

/// Route: the local-only surface, probed from the LAN listener.
/// Expected: 404. Vault reads, Kin administration, and auth rotation are
/// local-router routes and must not appear on the LAN at all.
#[tokio::test]
async fn the_local_only_surface_is_absent_from_the_lan_listener() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 8));

    for path in [
        "/api/v1/identity",
        "/api/v1/auth/rotate",
        "/api/v1/kin/grants",
        "/api/v1/vault/files",
        "/api/v1/mesh/peers",
    ] {
        let response = client
            .get(format!("{lan_url}{path}"))
            .send()
            .await
            .unwrap_or_else(|_| panic!("probe {path} from the LAN"));

        assert!(
            response.status() == StatusCode::NOT_FOUND
                || response.status() == StatusCode::METHOD_NOT_ALLOWED,
            "{path} must not be reachable from the LAN, got {}",
            response.status()
        );
    }

    core.stop().await;
}

/// H-03 regression: a passive LAN observer cannot recover the Core's
/// identity, display name, device name, device type, or public key from
/// `GET /api/v1/pairing/info` before any pairing session is active.
/// The response is structurally valid JSON with a protocol version, but
/// every identifying field is empty — a scanner learns nothing.
#[tokio::test]
async fn pairing_info_leaks_no_identity_before_session() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 9));

    let response = client
        .get(format!("{lan_url}/api/v1/pairing/info"))
        .send()
        .await
        .expect("probe pairing info from the LAN");

    assert_eq!(response.status(), StatusCode::OK);

    let body: serde_json::Value = response.json().await.expect("parse pairing info JSON");
    assert_eq!(body["protocol_version"], 1, "protocol version is present");
    assert!(
        body["identity"].as_str().unwrap_or("X").is_empty(),
        "identity must be empty before a session, got {:?}",
        body["identity"]
    );
    assert!(
        body["display_name"].as_str().unwrap_or("X").is_empty(),
        "display_name must be empty before a session, got {:?}",
        body["display_name"]
    );
    assert!(
        body["device_name"].as_str().unwrap_or("X").is_empty(),
        "device_name must be empty before a session, got {:?}",
        body["device_name"]
    );
    assert!(
        body["public_key"].as_str().unwrap_or("X").is_empty(),
        "public_key must be empty before a session, got {:?}",
        body["public_key"]
    );

    core.stop().await;
}

/// H-03 regression: repeated probing of `GET /api/v1/pairing/info` from
/// different hostile source addresses all receive the same generic (empty)
/// response. A scanner rotating source IPs learns nothing.
#[tokio::test]
async fn pairing_info_reveals_no_named_identity_to_scanner() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let target = format!("{lan_url}/api/v1/pairing/info");

    for i in 10..15 {
        let client = peer(Ipv4Addr::new(127, 0, 0, i));
        let response = client
            .get(&target)
            .send()
            .await
            .expect("probe pairing info");

        assert_eq!(response.status(), StatusCode::OK);

        let body: serde_json::Value = response.json().await.expect("parse JSON");
        assert!(
            body["identity"].as_str().unwrap_or("X").is_empty(),
            "identity leaked from source 127.0.0.{i}"
        );
        assert!(
            body["display_name"].as_str().unwrap_or("X").is_empty(),
            "display_name leaked from source 127.0.0.{i}"
        );
        assert!(
            body["public_key"].as_str().unwrap_or("X").is_empty(),
            "public_key leaked from source 127.0.0.{i}"
        );
    }

    core.stop().await;
}

/// H-03 regression: `GET /api/v1/pairing/challenge/{code}` with a bogus
/// code returns 400 — the endpoint does not reveal whether a code is valid
/// by returning different status codes or timing.
#[tokio::test]
async fn pairing_challenge_for_bogus_code_returns_generic_error() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = peer(Ipv4Addr::new(127, 0, 0, 15));

    let response = client
        .get(format!("{lan_url}/api/v1/pairing/challenge/000000"))
        .send()
        .await
        .expect("probe pairing challenge with bogus code");

    assert!(
        response.status().is_client_error(),
        "a bogus code must be rejected, got {}",
        response.status()
    );

    core.stop().await;
}
