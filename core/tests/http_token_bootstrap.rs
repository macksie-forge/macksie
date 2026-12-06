//! Regression tests for H-02: the local bearer token must never leave the
//! Core through an unauthenticated response.
//!
//! Before this change the dashboard root injected the token into page
//! JavaScript, which made the token readable by any process on the host that
//! could reach `127.0.0.1:7331` — a different local Unix user, a background
//! process, or something that bound the port first. These tests pin the
//! closed behavior and the debug-only escape hatch that replaced it.

mod common;

use reqwest::StatusCode;

/// The acceptance criterion in its most literal form: not one byte of the
/// token file appears in an unauthenticated `GET /`.
#[tokio::test]
async fn unauthenticated_dashboard_contains_no_token_bytes() {
    let core = common::TestCore::spawn().await;
    let token = core.token();

    let response = reqwest::get(core.url.clone()).await.expect("GET /");
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.text().await.expect("dashboard body");

    assert!(!body.is_empty(), "dashboard must still be served");
    assert!(
        !body.contains(&token),
        "the auth token appeared in an unauthenticated response"
    );
    assert!(
        !body.contains("MACKSIE_AUTH_TOKEN ="),
        "the page must not assign a bearer token"
    );

    core.stop().await;
}

/// The token must not reappear through a side channel: no cookie, no
/// echoed Authorization header, no bearer literal anywhere in the headers.
#[tokio::test]
async fn dashboard_response_carries_no_credential_headers() {
    let core = common::TestCore::spawn().await;
    let token = core.token();

    let response = reqwest::get(core.url.clone()).await.expect("GET /");

    assert!(
        response
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none(),
        "dashboard must not set a session cookie"
    );
    assert!(
        response
            .headers()
            .get(reqwest::header::AUTHORIZATION)
            .is_none(),
        "dashboard must not echo an Authorization header"
    );
    for (name, value) in response.headers() {
        let rendered = String::from_utf8_lossy(value.as_bytes());
        assert!(
            !rendered.contains(&token),
            "token leaked through the {name} header"
        );
    }

    core.stop().await;
}

/// Stands in for a different local Unix user: same loopback socket, but no
/// ability to read the 0600 token file. Every protected route must fail
/// closed, and a guessed token must not be accepted.
#[tokio::test]
async fn a_caller_without_the_token_file_cannot_authenticate() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let protected = format!("{}/api/v1/identity", core.url);

    let anonymous = client
        .get(&protected)
        .send()
        .await
        .expect("GET without a token");
    assert_eq!(
        anonymous.status(),
        StatusCode::UNAUTHORIZED,
        "a caller who cannot read the token file must be refused"
    );

    let guessed = client
        .get(&protected)
        .bearer_auth("not-the-real-token")
        .send()
        .await
        .expect("GET with a wrong token");
    assert_eq!(guessed.status(), StatusCode::UNAUTHORIZED);

    core.stop().await;
}

/// The `--dev-dashboard` launch token opens the page exactly once. The
/// second attempt with the same token gets the ordinary token-free page.
#[tokio::test]
async fn dev_launch_token_is_single_use() {
    let Ok((core, launch)) = common::TestCore::try_spawn_dev_dashboard().await else {
        // Release build: no launch token can exist. Covered by
        // `dev_dashboard_is_refused_in_release_builds`.
        return;
    };
    let token = core.token();
    let launch_url = format!("{}/?dev={launch}", core.url);

    let first = reqwest::get(&launch_url)
        .await
        .expect("first dev launch")
        .text()
        .await
        .expect("first body");
    assert!(
        first.contains(&token),
        "the launch token should redeem for a token-carrying page"
    );

    let second = reqwest::get(&launch_url)
        .await
        .expect("replayed dev launch")
        .text()
        .await
        .expect("second body");
    assert!(
        !second.contains(&token),
        "a launch token must not redeem twice"
    );

    core.stop().await;
}

/// A wrong `?dev=` value must not consume the pending launch token, and must
/// not serve a token itself.
#[tokio::test]
async fn a_wrong_dev_launch_token_is_rejected_without_burning_the_real_one() {
    let Ok((core, launch)) = common::TestCore::try_spawn_dev_dashboard().await else {
        return;
    };
    let token = core.token();

    let wrong = reqwest::get(format!("{}/?dev=wrong-launch-token", core.url))
        .await
        .expect("wrong dev launch")
        .text()
        .await
        .expect("wrong body");
    assert!(
        !wrong.contains(&token),
        "a wrong launch token served a token"
    );

    let right = reqwest::get(format!("{}/?dev={launch}", core.url))
        .await
        .expect("real dev launch")
        .text()
        .await
        .expect("real body");
    assert!(
        right.contains(&token),
        "the real launch token must survive a failed guess"
    );

    core.stop().await;
}

/// Production builds must not accept the flag at all.
#[tokio::test]
async fn dev_dashboard_is_refused_in_release_builds() {
    let outcome = common::TestCore::try_spawn_dev_dashboard().await;

    if cfg!(debug_assertions) {
        let (core, launch) = outcome.expect("debug builds mint a launch token");
        assert!(!launch.is_empty());
        core.stop().await;
    } else {
        let error = outcome
            .err()
            .expect("a release build must refuse --dev-dashboard");
        assert!(
            error.contains("release build"),
            "unexpected refusal reason: {error}"
        );
    }
}

/// Rotation invalidates the old token, and a client that re-reads the token
/// file — which is what the desktop app's Tauri command does on every
/// request — recovers without any page-level bootstrap.
#[tokio::test]
async fn rotation_invalidates_old_sessions_and_a_file_reread_recovers() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let old_token = core.token();
    let protected = format!("{}/api/v1/identity", core.url);

    let rotated = client
        .post(format!("{}/api/v1/auth/rotate", core.url))
        .bearer_auth(&old_token)
        .send()
        .await
        .expect("rotate the token");
    assert_eq!(rotated.status(), StatusCode::OK);

    let stale = client
        .get(&protected)
        .bearer_auth(&old_token)
        .send()
        .await
        .expect("GET with the rotated-out token");
    assert_eq!(
        stale.status(),
        StatusCode::UNAUTHORIZED,
        "rotation must invalidate the old session immediately"
    );

    // The recovery path: read the token file again, exactly as the Tauri
    // command layer does. No unauthenticated page is involved.
    let fresh_token = core.token();
    assert_ne!(fresh_token, old_token, "rotation must change the token");

    let recovered = client
        .get(&protected)
        .bearer_auth(&fresh_token)
        .send()
        .await
        .expect("GET with the rotated-in token");
    assert_eq!(recovered.status(), StatusCode::OK);

    core.stop().await;
}
