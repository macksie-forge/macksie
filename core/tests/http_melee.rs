//! HTTP integration tests for the Melee Ward endpoints: match results,
//! tournaments, replays, and leaderboard — all exercised through the
//! real HTTP stack on a throwaway state dir.

mod common;

use serde_json::Value;

#[tokio::test]
async fn list_match_results_starts_empty() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/matches", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/melee/matches");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("matches JSON");
    assert_eq!(body.as_array().expect("matches array").len(), 0);
}

#[tokio::test]
async fn list_tournaments_starts_empty() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/tournaments", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/melee/tournaments");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("tournaments JSON");
    assert_eq!(body.as_array().expect("tournaments array").len(), 0);
}

#[tokio::test]
async fn list_replays_starts_empty() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/replays", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/melee/replays");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("replays JSON");
    assert_eq!(body.as_array().expect("replays array").len(), 0);
}

#[tokio::test]
async fn leaderboard_starts_empty() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/leaderboard/luanti", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/melee/leaderboard/luanti");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("leaderboard JSON");
    assert_eq!(body.as_array().expect("leaderboard array").len(), 0);
}

#[tokio::test]
async fn create_tournament_returns_tournament() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/melee/tournaments", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "game": "openra",
            "max_players": 8,
            "signature": "test-sig",
        }))
        .send()
        .await
        .expect("POST /api/v1/melee/tournaments");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("tournament JSON");
    assert_eq!(body["game"], "openra");
    assert_eq!(body["max_players"], 8);
    assert_eq!(body["state"], "Open");
    assert!(body["tournament_id"].is_string());

    // Verify it shows up in the list
    let list = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/tournaments", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("list tournaments");
    let list_body: Value = list.json().await.expect("list JSON");
    assert_eq!(list_body.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn join_tournament_increments_player_count() {
    let core = common::TestCore::spawn().await;

    // Create
    let create = reqwest::Client::new()
        .post(format!("{}/api/v1/melee/tournaments", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "game": "openra",
            "max_players": 4,
            "signature": "sig",
        }))
        .send()
        .await
        .expect("create tournament");
    let tournament: Value = create.json().await.expect("tournament JSON");
    let tid = tournament["tournament_id"].as_str().unwrap();

    // Join
    let join = reqwest::Client::new()
        .post(format!("{}/api/v1/melee/tournaments/{tid}/join", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("join tournament");
    assert_eq!(join.status(), reqwest::StatusCode::OK);
    let joined: Value = join.json().await.expect("joined JSON");
    assert_eq!(joined["players"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn store_replay_returns_entry() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/melee/replays", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "session_id": "test-session",
            "game": "luanti",
            "blake3_hash": "abc123",
            "size_bytes": 1024,
        }))
        .send()
        .await
        .expect("POST /api/v1/melee/replays");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("replay JSON");
    assert_eq!(body["game"], "luanti");
    assert_eq!(body["blake3_hash"], "abc123");
    assert_eq!(body["size_bytes"], 1024);
    assert!(body["replay_id"].is_string());

    // Verify it shows up in the list
    let list = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/replays", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("list replays");
    let list_body: Value = list.json().await.expect("list JSON");
    assert_eq!(list_body.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn game_filter_works() {
    let core = common::TestCore::spawn().await;

    // Store replays for two games
    for (game, hash) in [("luanti", "aaa"), ("openra", "bbb")] {
        reqwest::Client::new()
            .post(format!("{}/api/v1/melee/replays", core.url))
            .bearer_auth(core.token())
            .json(&serde_json::json!({
                "session_id": "s1",
                "game": game,
                "blake3_hash": hash,
                "size_bytes": 100,
            }))
            .send()
            .await
            .expect("store replay");
    }

    // Filter by luanti
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/replays?game=luanti", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("filter replays");
    let body: Value = response.json().await.expect("filtered JSON");
    let arr = body.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["game"], "luanti");
}

#[tokio::test]
async fn melee_routes_require_auth() {
    let core = common::TestCore::spawn().await;

    // No token → 401
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/melee/matches", core.url))
        .send()
        .await
        .expect("unauthenticated request");
    assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
}
