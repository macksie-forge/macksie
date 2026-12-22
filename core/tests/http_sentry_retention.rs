//! Sentry clip storage + retention over HTTP: Keep / Pin / Delete, the
//! auto-age rule (OFF by default), real unlinking, path-traversal-safe
//! ids, Range-served clips, and a second member (even in the owner's
//! circle) getting a flat 404.

mod sentry_support;
use macksie_core::camera_clips::{Event, clips_root};
use sentry_support::*;
use serde_json::json;
use std::path::Path;
use tempfile::TempDir;

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// Lay down one kept clip (fake bytes) + poster + index entry.
fn seed_clip(root: &Path, camera: &str, id: &str, started_at: u64, size: usize) {
    let rel_dir = "clips/2026/01/02";
    let dir = root.join(camera).join(rel_dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.mp4")), pattern(size)).unwrap();
    std::fs::write(dir.join(format!("{id}.jpg")), [0xFF, 0xD8, 0xFF, 0xD9]).unwrap();
    let index = root.join(camera).join("index.json");
    let mut events: Vec<Event> = macksie_core::state_seal::read_to_string(&index)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    events.push(Event {
        id: id.into(),
        camera_id: camera.into(),
        started_at,
        ended_at: started_at + 30,
        trigger: "motion".into(),
        poster: Some(format!("{rel_dir}/{id}.jpg")),
        clip: Some(format!("{rel_dir}/{id}.mp4")),
        kept: true,
        pinned: false,
        size_bytes: size as u64 + 4,
        linked_to: None,
        partial: false,
    });
    std::fs::write(&index, serde_json::to_string(&events).unwrap()).unwrap();
}

async fn get(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: Option<&str>,
    range: Option<&str>,
) -> reqwest::Response {
    let mut r = client.get(format!("{base}{path}"));
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    if let Some(range) = range {
        r = r.header("Range", range);
    }
    r.send().await.expect("get")
}

#[tokio::test]
async fn clips_are_range_served_owner_only_and_traversal_safe() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let root = clips_root(Some(dir.path()));
    let cam = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    seed_clip(&root, &cam, "ev-one", 1_000, 5000);

    // The list names ids and facts, never a file path; the disk note rides along.
    let (status, list) = call(
        &client,
        &base,
        "GET",
        &format!("/api/v1/sentry/cameras/{cam}/clips"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["clips"][0]["id"], "ev-one");
    assert!(list["disk"]["low"].is_boolean());
    assert!(
        !list.to_string().contains("clips/2026"),
        "no file paths on the wire: {list}"
    );

    // Whole file: headers say private, no-store, ranges accepted, no download name.
    let whole = get(
        &client,
        &base,
        &format!("/api/v1/sentry/cameras/{cam}/clips/ev-one"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(whole.status(), 200);
    assert_eq!(whole.headers()["cache-control"], "no-store, private");
    assert_eq!(whole.headers()["accept-ranges"], "bytes");
    assert_eq!(whole.headers()["content-type"], "video/mp4");
    assert!(whole.headers().get("content-disposition").is_none());
    assert_eq!(whole.bytes().await.unwrap().to_vec(), pattern(5000));

    // Range: middle, open-ended, suffix, past-the-end clamp, unsatisfiable.
    let url = format!("/api/v1/sentry/cameras/{cam}/clips/ev-one");
    let part = get(&client, &base, &url, Some(&knight), Some("bytes=100-199")).await;
    assert_eq!(part.status(), 206);
    assert_eq!(part.headers()["content-range"], "bytes 100-199/5000");
    assert_eq!(
        part.bytes().await.unwrap().to_vec(),
        pattern(5000)[100..200].to_vec()
    );
    let tail = get(&client, &base, &url, Some(&knight), Some("bytes=4990-")).await;
    assert_eq!(tail.status(), 206);
    assert_eq!(
        tail.bytes().await.unwrap().to_vec(),
        pattern(5000)[4990..].to_vec()
    );
    let suffix = get(&client, &base, &url, Some(&knight), Some("bytes=-50")).await;
    assert_eq!(
        suffix.bytes().await.unwrap().to_vec(),
        pattern(5000)[4950..].to_vec()
    );
    let clamp = get(
        &client,
        &base,
        &url,
        Some(&knight),
        Some("bytes=4000-99999"),
    )
    .await;
    assert_eq!(clamp.status(), 206);
    assert_eq!(clamp.headers()["content-range"], "bytes 4000-4999/5000");
    assert_eq!(
        get(&client, &base, &url, Some(&knight), Some("bytes=9999-"))
            .await
            .status(),
        416
    );
    // An explicit download is the only time a file name is offered.
    let dl = get(
        &client,
        &base,
        &format!("{url}?download=1"),
        Some(&knight),
        None,
    )
    .await;
    assert!(
        dl.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .contains("ev-one.mp4")
    );
    // Poster.
    let poster = get(
        &client,
        &base,
        &format!("{url}/poster.jpg"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(poster.status(), 200);
    assert_eq!(poster.headers()["content-type"], "image/jpeg");

    // No session: 401. The owner's circle member: a flat 404 on EVERY clip road.
    assert_eq!(get(&client, &base, &url, None, None).await.status(), 401);
    for path in [
        format!("/api/v1/sentry/cameras/{cam}/clips"),
        url.clone(),
        format!("{url}/poster.jpg"),
    ] {
        assert_eq!(
            get(&client, &base, &path, Some(&dame), None).await.status(),
            404,
            "{path}"
        );
    }
    let (s, _) = call(
        &client,
        &base,
        "PATCH",
        &url,
        Some(&dame),
        Some(json!({"pinned": true})),
    )
    .await;
    assert_eq!(s, 404);
    let (s, _) = call(&client, &base, "DELETE", &url, Some(&dame), None).await;
    assert_eq!(s, 404);
    assert!(
        root.join(&cam).join("clips/2026/01/02/ev-one.mp4").exists(),
        "her delete did nothing"
    );

    // Traversal: ids are plain words; anything else is simply not there.
    for evil in [
        "..",
        "%2e%2e",
        "..%2f..%2findex.json",
        "ev-one%2f..%2f..%2findex.json",
        "ev-one%00",
    ] {
        let r = get(
            &client,
            &base,
            &format!("/api/v1/sentry/cameras/{cam}/clips/{evil}"),
            Some(&knight),
            None,
        )
        .await;
        assert_eq!(r.status(), 404, "{evil}");
    }
    for evil in ["..%2f..%2fetc", "x%2f..%2f..", "cam%00x"] {
        let r = get(
            &client,
            &base,
            &format!("/api/v1/sentry/cameras/{evil}/clips"),
            Some(&knight),
            None,
        )
        .await;
        assert_eq!(r.status(), 404, "camera id {evil}");
    }
    // A tampered index (hand-edited to point outside the camera folder) is not followed.
    let outside = dir.path().join("secret.txt");
    std::fs::write(&outside, b"top secret").unwrap();
    let index = root.join(&cam).join("index.json");
    let tampered = macksie_core::state_seal::read_to_string(&index)
        .unwrap()
        .replace("clips/2026/01/02/ev-one.mp4", "../../../secret.txt");
    std::fs::write(&index, tampered).unwrap();
    let r = get(&client, &base, &url, Some(&knight), None).await;
    assert_eq!(
        r.status(),
        404,
        "an index entry pointing outside the camera folder is never served"
    );
    core.stop().await;
}

#[tokio::test]
async fn keep_pin_delete_and_the_auto_age_rule_that_is_off_until_asked() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let root = clips_root(Some(dir.path()));
    let cam = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    let old = now - 40 * 86_400;
    seed_clip(&root, &cam, "ev-old", old, 1000);
    seed_clip(&root, &cam, "ev-pinned", old + 10, 1000);
    seed_clip(&root, &cam, "ev-new", now - 60, 1000);
    let clip = |id: &str| root.join(&cam).join(format!("clips/2026/01/02/{id}.mp4"));
    let url = |id: &str| format!("/api/v1/sentry/cameras/{cam}/clips/{id}");

    // Default: no rule. Adding a camera and listing deletes nothing.
    let (_, view) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(
        view["cameras"][0]["retention"],
        json!({"age_days": null, "max_gb": null})
    );
    assert!(clip("ev-old").exists());

    // Pin one; un-keep one; both are the member's own marks.
    let (s, pinned) = call(
        &client,
        &base,
        "PATCH",
        &url("ev-pinned"),
        Some(&knight),
        Some(json!({"pinned": true})),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(pinned["clip"]["pinned"], true);
    let (_, unkept) = call(
        &client,
        &base,
        "PATCH",
        &url("ev-new"),
        Some(&knight),
        Some(json!({"kept": false})),
    )
    .await;
    assert_eq!(unkept["clip"]["kept"], false);
    let (s, _) = call(
        &client,
        &base,
        "PATCH",
        &url("ev-nope"),
        Some(&knight),
        Some(json!({"pinned": true})),
    )
    .await;
    assert_eq!(s, 404);

    // A silly rule is refused in words; a real one applies at once, spares the pin
    // and the fresh clip, and unlinks the old bytes.
    let (s, _) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/sentry/cameras/{cam}/retention"),
        Some(&knight),
        Some(json!({"age_days": 0})),
    )
    .await;
    assert_eq!(s, 400);
    assert!(clip("ev-old").exists());
    let (s, applied) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/sentry/cameras/{cam}/retention"),
        Some(&knight),
        Some(json!({"age_days": 30})),
    )
    .await;
    assert_eq!(s, 200, "{applied}");
    assert_eq!(applied["deleted"], 1);
    assert!(
        !clip("ev-old").exists(),
        "the aged clip's bytes are really gone"
    );
    assert!(
        root.join(&cam).join("clips/2026/01/02/ev-old.jpg").exists() == false,
        "and its poster"
    );
    assert!(clip("ev-pinned").exists() && clip("ev-new").exists());
    let index =
        macksie_core::state_seal::read_to_string(root.join(&cam).join("index.json")).unwrap();
    assert!(!index.contains("ev-old"));

    // Turning the rule back off restores "keep everything".
    let (_, off) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/sentry/cameras/{cam}/retention"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(off["deleted"], 0);
    assert_eq!(
        off["camera"]["retention"],
        json!({"age_days": null, "max_gb": null})
    );

    // Explicit Delete: real, and a second time it is not there.
    let (s, _) = call(
        &client,
        &base,
        "DELETE",
        &url("ev-pinned"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    assert!(!clip("ev-pinned").exists());
    let (s, _) = call(
        &client,
        &base,
        "DELETE",
        &url("ev-pinned"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 404);

    // Save-the-last-30-seconds needs a watched camera (no ring while off).
    let (s, _) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/sentry/cameras/{cam}/clips/save-last"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 403);
    core.stop().await;
}

#[tokio::test]
async fn remove_asks_keep_or_delete_and_a_kept_archive_stays_the_owners_alone() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let root = clips_root(Some(dir.path()));

    let keep = add_camera(
        &client,
        &base,
        &knight,
        "Keep me",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    let toss = add_camera(
        &client,
        &base,
        &knight,
        "Toss me",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    seed_clip(&root, &keep, "ev-k", now - 100, 800);
    seed_clip(&root, &toss, "ev-t", now - 100, 800);

    // DELETE with no body defaults to keeping the clips (never silent deletion).
    let (s, removed) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/sentry/cameras/{keep}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200, "{removed}");
    assert_eq!(removed["keep_clips"], true);
    assert!(root.join(&keep).join("clips/2026/01/02/ev-k.mp4").exists());
    // The explicit choice to delete unlinks everything.
    let (s, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/sentry/cameras/{toss}"),
        Some(&knight),
        Some(json!({"keep_clips": false})),
    )
    .await;
    assert_eq!(s, 200);
    assert!(
        !root.join(&toss).exists(),
        "the camera's whole clip folder is gone"
    );

    // The kept clips are listed as an archive for the owner, and still playable.
    let (_, arch) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/archives",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(arch["archives"][0]["camera_id"], keep.as_str());
    assert_eq!(arch["archives"][0]["clips"], 1);
    let (s, list) = call(
        &client,
        &base,
        "GET",
        &format!("/api/v1/sentry/cameras/{keep}/clips"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(list["removed_camera"], true);
    let played = get(
        &client,
        &base,
        &format!("/api/v1/sentry/cameras/{keep}/clips/ev-k"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(played.status(), 200);
    // The owner's circle sees no archive and cannot open or delete it.
    let (_, none) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/archives",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(none["archives"].as_array().unwrap().len(), 0);
    assert_eq!(
        get(
            &client,
            &base,
            &format!("/api/v1/sentry/cameras/{keep}/clips/ev-k"),
            Some(&dame),
            None
        )
        .await
        .status(),
        404
    );
    let (s, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/sentry/archives/{keep}"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s, 404);
    assert!(root.join(&keep).exists());
    // The owner can delete the archive for good.
    let (s, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/sentry/archives/{keep}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    assert!(!root.join(&keep).exists());
    core.stop().await;
}

#[tokio::test]
async fn save_the_last_thirty_seconds_pulls_a_real_clip_from_the_live_ring() {
    if !have_tools() {
        return;
    }
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let synth = Synth::spawn("rtsp", None);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let root = clips_root(Some(dir.path()));
    let cam = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        &synth.rtsp("still"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &cam, true).await;
    wait_state(&client, &base, &knight, &cam, "live", 30).await;
    let ring = macksie_core::camera_ingest::ring_root(Some(dir.path()))
        .join(&cam)
        .join("ring");
    wait_until(25, "three finished segments", || {
        macksie_core::camera_ingest::finished_segments(&ring).len() >= 3
    })
    .await;
    let (s, saved) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/sentry/cameras/{cam}/clips/save-last"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 200, "{saved}");
    assert_eq!(saved["clip"]["trigger"], "manual");
    let id = saved["clip"]["id"].as_str().unwrap();
    let played = get(
        &client,
        &base,
        &format!("/api/v1/sentry/cameras/{cam}/clips/{id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(played.status(), 200);
    let bytes = played.bytes().await.unwrap();
    assert!(
        bytes.len() > 1000 && &bytes[4..8] == b"ftyp",
        "a real MP4 came back"
    );
    // Only the member's own hand made it: still no event files besides this one.
    assert_eq!(
        macksie_core::camera_clips::ClipStore::new(root)
            .list(&cam)
            .len(),
        1
    );
    core.stop().await;
}
