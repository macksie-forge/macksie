//! HARP RUN #4 HARDENING (lane/harden-run4): the named-playlist
//! and track delete/update roads over real HTTP.
//!
//! The playlist/track roads shipped store-tested only; this file
//! pins them at the HTTP layer: the full playlist life cycle, the
//! delete-track cleanup across queue/playlist/playback, unknown
//! ids answering 404 (never 400/500), malformed bodies answering
//! 4xx in plain words, the stated size caps, and — with state
//! pre-seeded before boot — another owner's playlists and tracks
//! answering the same 404 as ones that do not exist (no oracle).
//!
//! Harp's roads ride the node's own bearer token and act as the
//! node's identity (the module's documented local-only shape), so
//! the "wrong owner" here is a foreign owner_identity resting in
//! the store files, exactly what a federated or migrated catalog
//! could hold.

mod common;

use reqwest::StatusCode;
use serde_json::{Value, json};

async fn call(
    client: &reqwest::Client,
    core: &common::TestCore,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let token = core.token();
    let url = format!("{}{path}", core.url);
    let mut request = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        "PATCH" => client.patch(url),
        "DELETE" => client.delete(url),
        other => panic!("method {other}"),
    }
    .bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("response text");
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    (status, value)
}

async fn make_track(client: &reqwest::Client, core: &common::TestCore, title: &str) -> String {
    let (status, track) = call(
        client,
        core,
        "POST",
        "/api/v1/harp/tracks",
        Some(json!({
            "title": title,
            "audio_ref": format!("vault/{title}"),
            "kind": "music",
            "duration_seconds": 120,
        })),
    )
    .await;
    assert_eq!(status, 200, "create track {title}: {track}");
    track["track_id"].as_str().expect("track id").to_string()
}

#[tokio::test]
async fn playlist_lifecycle_and_track_delete_cleanup_over_http() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let a = make_track(&client, &core, "alpha").await;
    let b = make_track(&client, &core, "beta").await;

    // Create + read back.
    let (status, playlist) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/playlists",
        Some(json!({ "name": "Evening" })),
    )
    .await;
    assert_eq!(status, 200, "create playlist: {playlist}");
    let playlist_id = playlist["playlist_id"]
        .as_str()
        .expect("playlist id")
        .to_string();
    assert_eq!(playlist["name"], "Evening");
    assert_eq!(playlist["track_ids"].as_array().map(Vec::len), Some(0));

    // Add both tracks, then reorder them.
    for track in [&a, &b] {
        let (status, view) = call(
            &client,
            &core,
            "POST",
            &format!("/api/v1/harp/playlists/{playlist_id}/tracks"),
            Some(json!({ "track_id": track })),
        )
        .await;
        assert_eq!(status, 200, "add track: {view}");
    }
    let (status, view) = call(
        &client,
        &core,
        "POST",
        &format!("/api/v1/harp/playlists/{playlist_id}/order"),
        Some(json!({ "track_ids": [b, a] })),
    )
    .await;
    assert_eq!(status, 200, "reorder: {view}");
    assert_eq!(view["track_ids"], json!([b, a]));

    // Rename.
    let (status, view) = call(
        &client,
        &core,
        "PATCH",
        &format!("/api/v1/harp/playlists/{playlist_id}"),
        Some(json!({ "name": "Night" })),
    )
    .await;
    assert_eq!(status, 200, "rename: {view}");
    assert_eq!(view["name"], "Night");

    // Queue track A and set playback state for it, so the track
    // delete below has something to clean in all three places.
    let (status, queue) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/queue",
        Some(json!({ "track_id": a })),
    )
    .await;
    assert_eq!(status, 200, "queue: {queue}");
    let (status, _) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/playback",
        Some(json!({ "episode_key": a, "position_seconds": 42 })),
    )
    .await;
    assert_eq!(status, 200, "set playback");

    // PATCH the track: the edit stands and the track still
    // carries a signature (re-signed, not left stale).
    let (status, updated) = call(
        &client,
        &core,
        "PATCH",
        &format!("/api/v1/harp/tracks/{b}"),
        Some(json!({ "title": "beta (remaster)" })),
    )
    .await;
    assert_eq!(status, 200, "patch track: {updated}");
    assert_eq!(updated["title"], "beta (remaster)");
    assert!(
        !updated["signature"].as_str().unwrap_or("").is_empty(),
        "an edited track is re-signed: {updated}"
    );

    // Delete track A: queue, playlist, and playback all forget it.
    let (status, body) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/tracks/{a}"),
        None,
    )
    .await;
    assert_eq!(status, 200, "delete track: {body}");
    assert_eq!(body["deleted"], true);

    let (status, queue) = call(&client, &core, "GET", "/api/v1/harp/queue", None).await;
    assert_eq!(status, 200);
    assert_eq!(
        queue["track_ids"].as_array().map(Vec::len),
        Some(0),
        "queue cleaned: {queue}"
    );

    let (status, view) = call(
        &client,
        &core,
        "GET",
        &format!("/api/v1/harp/playlists/{playlist_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["track_ids"], json!([b]), "playlist cleaned: {view}");

    let (status, playback) = call(&client, &core, "GET", "/api/v1/harp/playback", None).await;
    assert_eq!(status, 200);
    assert_eq!(
        playback.as_array().map(Vec::len),
        Some(0),
        "playback state cleaned: {playback}"
    );

    // Remove the last track by its own road, then delete the
    // playlist; afterwards it answers 404 like one that never was.
    let (status, view) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/playlists/{playlist_id}/tracks/{b}"),
        None,
    )
    .await;
    assert_eq!(status, 200, "remove track: {view}");
    assert_eq!(view["track_ids"].as_array().map(Vec::len), Some(0));

    let (status, _) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/playlists/{playlist_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        &core,
        "GET",
        &format!("/api/v1/harp/playlists/{playlist_id}"),
        None,
    )
    .await;
    assert_eq!(status, 404, "a deleted playlist is a missing playlist");
}

#[tokio::test]
async fn unknown_ids_404_and_bad_bodies_4xx_never_500() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let ghost = "00000000-0000-0000-0000-000000000000";

    // Unknown playlist ids on every playlist road.
    for (method, path, body) in [
        ("GET", format!("/api/v1/harp/playlists/{ghost}"), None),
        (
            "PATCH",
            format!("/api/v1/harp/playlists/{ghost}"),
            Some(json!({ "name": "x" })),
        ),
        ("DELETE", format!("/api/v1/harp/playlists/{ghost}"), None),
        (
            "POST",
            format!("/api/v1/harp/playlists/{ghost}/tracks"),
            Some(json!({ "track_id": ghost })),
        ),
        (
            "POST",
            format!("/api/v1/harp/playlists/{ghost}/order"),
            Some(json!({ "track_ids": [] })),
        ),
        (
            "DELETE",
            format!("/api/v1/harp/playlists/{ghost}/tracks/{ghost}"),
            None,
        ),
    ] {
        let (status, body) = call(&client, &core, method, &path, body).await;
        assert_eq!(status, 404, "{method} {path}: {body}");
    }

    // Unknown track ids.
    let (status, _) = call(
        &client,
        &core,
        "PATCH",
        &format!("/api/v1/harp/tracks/{ghost}"),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, 404, "patch unknown track");
    let (status, _) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/tracks/{ghost}"),
        None,
    )
    .await;
    assert_eq!(status, 404, "delete unknown track");
    let (status, _) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/queue",
        Some(json!({ "track_id": ghost })),
    )
    .await;
    assert_eq!(status, 404, "queue unknown track");

    // A real playlist: unknown track in, track-not-in-playlist
    // out, and a reorder naming the wrong set — all plain 4xx.
    let real = make_track(&client, &core, "real").await;
    let (status, playlist) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/playlists",
        Some(json!({ "name": "Pinned" })),
    )
    .await;
    assert_eq!(status, 200);
    let pid = playlist["playlist_id"].as_str().expect("id").to_string();

    let (status, body) = call(
        &client,
        &core,
        "POST",
        &format!("/api/v1/harp/playlists/{pid}/tracks"),
        Some(json!({ "track_id": ghost })),
    )
    .await;
    assert_eq!(status, 404, "add unknown track: {body}");

    let (status, body) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/playlists/{pid}/tracks/{real}"),
        None,
    )
    .await;
    assert_eq!(
        status, 400,
        "remove a track that is not in the playlist: {body}"
    );
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("not in playlist"),
        "{body}"
    );

    let (status, body) = call(
        &client,
        &core,
        "POST",
        &format!("/api/v1/harp/playlists/{pid}/order"),
        Some(json!({ "track_ids": [real] })),
    )
    .await;
    assert_eq!(
        status, 400,
        "reorder must name exactly the held tracks: {body}"
    );

    // A giant reorder payload against the empty playlist: a
    // plain refusal, and the playlist is untouched afterwards.
    let many: Vec<String> = (0..5000).map(|i| format!("ghost-{i}")).collect();
    let (status, _) = call(
        &client,
        &core,
        "POST",
        &format!("/api/v1/harp/playlists/{pid}/order"),
        Some(json!({ "track_ids": many })),
    )
    .await;
    assert_eq!(status, 400, "oversized reorder refuses plainly");
    let (status, view) = call(
        &client,
        &core,
        "GET",
        &format!("/api/v1/harp/playlists/{pid}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        view["track_ids"].as_array().map(Vec::len),
        Some(0),
        "no partial write"
    );

    // Validation refusals on create roads.
    for (path, body) in [
        (
            "/api/v1/harp/tracks",
            json!({ "title": "", "audio_ref": "vault/x", "kind": "music", "duration_seconds": 10 }),
        ),
        (
            "/api/v1/harp/tracks",
            json!({ "title": "x", "audio_ref": "vault/x", "kind": "music", "duration_seconds": 0 }),
        ),
        (
            "/api/v1/harp/tracks",
            json!({ "title": "x".repeat(257), "audio_ref": "vault/x", "kind": "music", "duration_seconds": 10 }),
        ),
        (
            "/api/v1/harp/tracks",
            json!({ "title": "x", "audio_ref": "r".repeat(1025), "kind": "music", "duration_seconds": 10 }),
        ),
        ("/api/v1/harp/playlists", json!({ "name": "" })),
        ("/api/v1/harp/playlists", json!({ "name": "n".repeat(257) })),
    ] {
        let (status, body) = call(&client, &core, "POST", path, Some(body)).await;
        assert_eq!(status, 400, "POST {path}: {body}");
        assert!(body["error"].is_string(), "plain-words error: {body}");
    }

    // The caps' exact edges stand: 256-byte title, 1024-byte
    // audio_ref, 256-byte playlist name.
    let (status, _) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/tracks",
        Some(json!({
            "title": "x".repeat(256),
            "audio_ref": "r".repeat(1024),
            "kind": "music",
            "duration_seconds": 10,
        })),
    )
    .await;
    assert_eq!(status, 200, "at-cap track stands");
    let (status, _) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/playlists",
        Some(json!({ "name": "n".repeat(256) })),
    )
    .await;
    assert_eq!(status, 200, "at-cap playlist name stands");

    // Malformed JSON, a missing field, and a wrong content
    // type: 4xx every time, never 500.
    let token = core.token();
    let malformed = client
        .post(format!("{}/api/v1/harp/playlists", core.url))
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body("{not json")
        .send()
        .await
        .expect("malformed request");
    assert!(
        malformed.status().is_client_error(),
        "malformed JSON: {}",
        malformed.status()
    );
    let (status, _) = call(
        &client,
        &core,
        "POST",
        "/api/v1/harp/playlists",
        Some(json!({ "wrong_field": 1 })),
    )
    .await;
    assert!(
        (400..500).contains(&status),
        "missing field answers 4xx, got {status}"
    );
    let wrong_type = client
        .post(format!("{}/api/v1/harp/playlists", core.url))
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, "text/plain")
        .body("name=hello")
        .send()
        .await
        .expect("wrong-type request");
    assert!(
        wrong_type.status().is_client_error(),
        "wrong content type: {}",
        wrong_type.status()
    );

    // No credential at all: refused before any handler runs.
    let anonymous = client
        .get(format!("{}/api/v1/harp/playlists", core.url))
        .send()
        .await
        .expect("anonymous request");
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn foreign_owned_playlists_and_tracks_answer_404_no_oracle() {
    // Pre-seed the store files with a foreign owner's playlist
    // and track before the Core boots and loads them.
    let dir = tempfile::tempdir().expect("tempdir");
    let foreign_track = json!({
        "protocol_version": 1,
        "track_id": "foreign-track-1",
        "title": "Not yours",
        "audio_ref": "vault/foreign",
        "kind": "music",
        "duration_seconds": 60,
        "creator_identity": "foreign.macksie.example",
        "value_block_id": null,
        "created_at_unix": 1,
        "signature": "AAAA",
    });
    std::fs::write(
        dir.path().join("harp_tracks.json"),
        json!({ "items": [foreign_track] }).to_string(),
    )
    .expect("seed tracks");
    let foreign_playlist = json!({
        "playlist_id": "foreign-playlist-1",
        "owner_identity": "foreign.macksie.example",
        "name": "Foreign shelf",
        "track_ids": ["foreign-track-1"],
        "created_at_unix": 1,
        "updated_at_unix": 1,
    });
    std::fs::write(
        dir.path().join("harp_playlists.json"),
        json!({ "items": [foreign_playlist] }).to_string(),
    )
    .expect("seed playlists");

    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let pid = "foreign-playlist-1";
    let tid = "foreign-track-1";

    // The owner's own list does not show the foreign playlist.
    let (status, mine) = call(&client, &core, "GET", "/api/v1/harp/playlists", None).await;
    assert_eq!(status, 200);
    assert_eq!(
        mine.as_array().map(Vec::len),
        Some(0),
        "foreign playlist hidden: {mine}"
    );

    // Every road onto it answers 404 — the same as a missing id.
    for (method, path, body) in [
        ("GET", format!("/api/v1/harp/playlists/{pid}"), None),
        (
            "PATCH",
            format!("/api/v1/harp/playlists/{pid}"),
            Some(json!({ "name": "stolen" })),
        ),
        ("DELETE", format!("/api/v1/harp/playlists/{pid}"), None),
        (
            "POST",
            format!("/api/v1/harp/playlists/{pid}/tracks"),
            Some(json!({ "track_id": tid })),
        ),
        (
            "POST",
            format!("/api/v1/harp/playlists/{pid}/order"),
            Some(json!({ "track_ids": [tid] })),
        ),
        (
            "DELETE",
            format!("/api/v1/harp/playlists/{pid}/tracks/{tid}"),
            None,
        ),
    ] {
        let (status, body) = call(&client, &core, method, &path, body).await;
        assert_eq!(status, 404, "{method} {path}: {body}");
    }

    // The foreign track: edit and delete both answer 404, and
    // the track itself still stands in the catalog afterwards.
    let (status, _) = call(
        &client,
        &core,
        "PATCH",
        &format!("/api/v1/harp/tracks/{tid}"),
        Some(json!({ "title": "stolen" })),
    )
    .await;
    assert_eq!(status, 404, "patch foreign track");
    let (status, _) = call(
        &client,
        &core,
        "DELETE",
        &format!("/api/v1/harp/tracks/{tid}"),
        None,
    )
    .await;
    assert_eq!(status, 404, "delete foreign track");
    let (status, tracks) = call(&client, &core, "GET", "/api/v1/harp/tracks", None).await;
    assert_eq!(status, 200);
    let titles: Vec<&str> = tracks
        .as_array()
        .expect("track list")
        .iter()
        .filter_map(|track| track["title"].as_str())
        .collect();
    assert_eq!(
        titles,
        vec!["Not yours"],
        "the foreign track is untouched: {tracks}"
    );
}
