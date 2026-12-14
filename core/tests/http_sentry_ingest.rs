//! Sentry ingest, proven with REAL ffmpeg against the synthetic camera
//! (no hardware): ingest starts only after the owner's switch is on;
//! Off kills the process and wipes the ring; credentials work and
//! never leak; a dead camera says so in plain words.

mod sentry_support;
use macksie_core::camera_ingest::{finished_segments, ring_root};
use sentry_support::*;
use serde_json::json;
use tempfile::TempDir;

#[tokio::test]
async fn the_synthetic_camera_is_a_real_rtsp_source() {
    if !have_tools() {
        return;
    }
    let synth = Synth::spawn("rtsp", None);
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-rtsp_transport",
            "tcp",
            "-show_entries",
            "stream=codec_name,width,height",
            "-of",
            "csv=p=0",
        ])
        .arg(synth.rtsp("testsrc"))
        .output()
        .expect("ffprobe");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "h264,640,360");
    // An unknown path is a 404, not a hang.
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-rtsp_transport", "tcp"])
        .arg(synth.rtsp("nonesuch"))
        .output()
        .expect("ffprobe");
    assert!(!out.status.success());
    // And the MJPEG flavour speaks multipart JPEG over HTTP.
    let mjpeg = Synth::spawn("mjpeg", None);
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(mjpeg.http("video"))
        .output()
        .expect("ffprobe mjpeg");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "mjpeg");
}

#[tokio::test]
async fn ingest_starts_only_when_watching_is_on_and_off_kills_and_wipes() {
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
    let needle = format!("127.0.0.1:{}/still", synth.port);
    let root = ring_root(Some(dir.path()));

    let id = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        &synth.rtsp("still"),
        json!({}),
    )
    .await;
    // Added, but NOT watching: no process, no ring, state words say off.
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    assert!(
        pids_with(&needle).is_empty(),
        "adding must never start ingest"
    );
    assert!(!root.join(&id).exists(), "no ring before watching");
    assert_eq!(state_of(&client, &base, &knight, &id).await.0, "off");

    // The owner's own hand turns it on.
    let (status, on) = watch(&client, &base, &knight, &id, true).await;
    assert_eq!(status, 200, "{on}");
    wait_state(&client, &base, &knight, &id, "live", 30).await;
    let pids = pids_with(&needle);
    assert_eq!(pids.len(), 1, "exactly one ffmpeg for the camera: {pids:?}");
    let ring = root.join(&id).join("ring");
    wait_until(20, "two finished ring segments", || {
        finished_segments(&ring).len() >= 2
    })
    .await;
    wait_until(10, "a snapshot", || {
        root.join(&id).join("snapshot.jpg").is_file()
    })
    .await;
    // Ring is on tmpfs-class storage, never under the state dir.
    assert!(!ring.starts_with(dir.path()));
    // The ring segments are real MPEG-TS video.
    let (_, first) = finished_segments(&ring)
        .into_iter()
        .next()
        .expect("segment");
    let probe = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(&first)
        .output()
        .expect("ffprobe segment");
    let kinds = String::from_utf8_lossy(&probe.stdout).to_string();
    assert!(kinds.contains("video"), "segment holds video: {kinds}");
    assert!(
        !kinds.contains("audio"),
        "audio is dropped by default: {kinds}"
    );

    // Off: the route answers only after the process is gone, and the
    // ring and snapshot are wiped in that same call.
    let (status, off) = watch(&client, &base, &knight, &id, false).await;
    assert_eq!(status, 200, "{off}");
    assert!(
        pids_with(&needle).is_empty(),
        "Off returned with ffmpeg still alive"
    );
    for pid in &pids {
        assert!(
            !std::path::Path::new(&format!("/proc/{pid}")).exists(),
            "pid {pid} still there"
        );
    }
    assert!(!root.join(&id).exists(), "ring + snapshot wiped by Off");
    assert_eq!(state_of(&client, &base, &knight, &id).await.0, "off");

    // And it can be switched on again by hand.
    let (status, _) = watch(&client, &base, &knight, &id, true).await;
    assert_eq!(status, 200);
    wait_state(&client, &base, &knight, &id, "live", 30).await;

    // Core exit stops every ingest and wipes the whole ring root.
    assert_eq!(pids_with(&needle).len(), 1);
    core.stop().await;
    assert!(
        pids_with(&needle).is_empty(),
        "Core exit left ffmpeg running"
    );
    assert!(!root.exists(), "Core exit left the ring on disk");
}

#[tokio::test]
async fn credentials_are_used_hidden_and_a_wrong_one_is_spoken_plainly() {
    if !have_tools() {
        return;
    }
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let synth = Synth::spawn("rtsp", Some("admin:s3cretpw"));
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();

    let good = add_camera(
        &client,
        &base,
        &knight,
        "Good",
        &synth.rtsp("still"),
        json!({"username": "admin", "password": "s3cretpw"}),
    )
    .await;
    let (status, _) = watch(&client, &base, &knight, &good, true).await;
    assert_eq!(status, 200);
    wait_state(&client, &base, &knight, &good, "live", 30).await;
    watch(&client, &base, &knight, &good, false).await;

    let bad = add_camera(
        &client,
        &base,
        &knight,
        "Bad",
        &synth.rtsp("still"),
        json!({"username": "admin", "password": "wrongpass1"}),
    )
    .await;
    watch(&client, &base, &knight, &bad, true).await;
    let problem = wait_state(&client, &base, &knight, &bad, "unreachable", 30).await;
    let words = problem.as_str().unwrap_or("").to_string();
    assert!(
        words.contains("name and password"),
        "plain words, got {words:?}"
    );
    // No road shows either password, however the camera failed.
    for path in ["/api/v1/sentry/cameras", "/api/v1/sentry/status"] {
        let (_, answer) = call(&client, &base, "GET", path, Some(&knight), None).await;
        let text = answer.to_string();
        assert!(
            !text.contains("s3cretpw") && !text.contains("wrongpass1"),
            "{path}: {text}"
        );
    }
    // Off still returns promptly while the supervisor is in backoff.
    let began = std::time::Instant::now();
    let (status, _) = watch(&client, &base, &knight, &bad, false).await;
    assert_eq!(status, 200);
    assert!(began.elapsed().as_secs() < 5);
    core.stop().await;
}

#[tokio::test]
async fn a_dead_camera_is_unreachable_and_a_restart_resumes_only_what_was_left_on() {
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

    // Nothing listens on this port.
    let dead = add_camera(
        &client,
        &base,
        &knight,
        "Dead",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &dead, true).await;
    let problem = wait_state(&client, &base, &knight, &dead, "unreachable", 30).await;
    assert!(
        problem.as_str().unwrap_or("").contains("camera"),
        "{problem}"
    );

    // One camera on, one off; restart the Core.
    let on = add_camera(
        &client,
        &base,
        &knight,
        "On",
        &synth.rtsp("still"),
        json!({}),
    )
    .await;
    let off = add_camera(
        &client,
        &base,
        &knight,
        "Off",
        &synth.rtsp("still"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &on, true).await;
    watch(&client, &base, &knight, &dead, false).await;
    wait_state(&client, &base, &knight, &on, "live", 30).await;
    core.stop().await;
    assert!(pids_with(&format!("127.0.0.1:{}/still", synth.port)).is_empty());

    let core = spawn_core(dir.path()).await;
    let base = core.url.clone();
    // A restart is not a revoke: the camera left ON resumes by itself...
    wait_state(&client, &base, &knight, &on, "live", 30).await;
    // ...and the camera left OFF stays dark.
    assert_eq!(state_of(&client, &base, &knight, &off).await.0, "off");
    assert_eq!(
        pids_with(&format!("127.0.0.1:{}/still", synth.port)).len(),
        1
    );
    core.stop().await;
}
