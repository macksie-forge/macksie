//! Sentry's live roads over HTTP, with real ffmpeg + the synthetic
//! camera: snapshot, HLS playlist + segments from the ring (door-safe
//! sizes), the two-viewer cap, rate limits, no-store headers, and
//! 403 whenever the camera is off — viewing never wakes a camera.

mod sentry_support;
use sentry_support::*;
use serde_json::json;
use tempfile::TempDir;

async fn raw(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: Option<&str>,
) -> reqwest::Response {
    let mut r = client.get(format!("{base}{path}"));
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    r.send().await.expect("get")
}

#[tokio::test]
async fn off_means_forbidden_and_a_stranger_means_not_found() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let cam = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        "rtsp://127.0.0.1:9/ch0",
        json!({}),
    )
    .await;
    let roads = [
        format!("/api/v1/sentry/cameras/{cam}/snapshot.jpg"),
        format!("/api/v1/sentry/cameras/{cam}/live.m3u8"),
        format!("/api/v1/sentry/cameras/{cam}/live/seg-1.ts"),
    ];
    for road in &roads {
        // Added but never switched on: there is nothing to see, and asking does not wake it.
        assert_eq!(
            raw(&client, &base, road, Some(&knight)).await.status(),
            403,
            "{road}"
        );
        assert_eq!(
            raw(&client, &base, road, Some(&dame)).await.status(),
            404,
            "{road}"
        );
        assert_eq!(
            raw(&client, &base, road, None).await.status(),
            401,
            "{road}"
        );
    }
    assert_eq!(
        state_of(&client, &base, &knight, &cam).await.0,
        "off",
        "viewing woke nothing"
    );
    // Off again after on: 403 once more, instantly.
    watch(&client, &base, &knight, &cam, true).await;
    watch(&client, &base, &knight, &cam, false).await;
    assert_eq!(
        raw(&client, &base, &roads[0], Some(&knight)).await.status(),
        403
    );
    core.stop().await;
}

#[tokio::test]
async fn snapshot_and_hls_come_from_the_ring_door_safe_private_and_capped() {
    if !have_tools() {
        return;
    }
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let phone = extra_session(dir.path(), "knight", now);
    let tablet = extra_session(dir.path(), "knight", now);
    let synth = Synth::spawn("rtsp", None);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.clone();
    let cam = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        &synth.rtsp("testsrc"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &cam, true).await;
    wait_state(&client, &base, &knight, &cam, "live", 30).await;
    let ring = macksie_core::camera_ingest::ring_root(Some(dir.path()))
        .join(&cam)
        .join("ring");
    wait_until(30, "four finished segments", || {
        macksie_core::camera_ingest::finished_segments(&ring).len() >= 4
    })
    .await;

    // Snapshot: a real JPEG, never cached.
    let snap_path = format!("/api/v1/sentry/cameras/{cam}/snapshot.jpg");
    wait_until(10, "a snapshot", || {
        ring.parent().unwrap().join("snapshot.jpg").is_file()
    })
    .await;
    let snap = raw(&client, &base, &snap_path, Some(&knight)).await;
    assert_eq!(snap.status(), 200);
    assert_eq!(snap.headers()["cache-control"], "no-store, private");
    assert_eq!(snap.headers()["content-type"], "image/jpeg");
    assert_eq!(&snap.bytes().await.unwrap()[..2], &[0xFF, 0xD8]);

    // Playlist: HLS, private, listing only segments that exist, each door-safe.
    let list_path = format!("/api/v1/sentry/cameras/{cam}/live.m3u8");
    let list = raw(&client, &base, &list_path, Some(&knight)).await;
    assert_eq!(list.status(), 200);
    assert_eq!(list.headers()["cache-control"], "no-store, private");
    assert_eq!(
        list.headers()["content-type"],
        "application/vnd.apple.mpegurl"
    );
    let text = list.text().await.unwrap();
    assert!(text.starts_with("#EXTM3U"), "{text}");
    let names: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("live/seg-"))
        .collect();
    assert!(names.len() >= 2, "{text}");
    for name in &names {
        let seg = raw(
            &client,
            &base,
            &format!("/api/v1/sentry/cameras/{cam}/{name}"),
            Some(&knight),
        )
        .await;
        assert_eq!(seg.status(), 200, "{name}");
        assert_eq!(seg.headers()["cache-control"], "no-store, private");
        assert_eq!(seg.headers()["content-type"], "video/mp2t");
        let bytes = seg.bytes().await.unwrap();
        assert!(
            bytes.len() < 4 * 1024 * 1024,
            "{name} is {} bytes — not door-safe",
            bytes.len()
        );
        assert_eq!(bytes[0], 0x47, "an MPEG-TS packet");
    }
    // ffmpeg itself plays the playlist (header-authenticated), start to finish.
    let mut child = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "warning",
            "-nostdin",
            "-rw_timeout",
            "8000000",
            "-headers",
        ])
        .arg(format!("Authorization: Bearer {knight}\r\n"))
        .args(["-i"])
        .arg(format!("{base}{list_path}"))
        .args(["-t", "3", "-f", "null", "-"])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let began = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break Some(status);
        }
        if began.elapsed().as_secs() > 25 {
            let _ = child.kill();
            break None;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).ok();
    let _ = child.wait();
    assert!(
        status.is_some_and(|s| s.success()),
        "ffmpeg could not play the live playlist: {stderr}"
    );

    // Names that are not `seg-<digits>.ts` are not there; an unfinished/old one is gone.
    for evil in [
        "seg-1.ts.bak",
        "seg-..%2f..%2fx.ts",
        "seg-.ts",
        "..%2fsnapshot.jpg",
        "seg-99999999.ts",
    ] {
        let r = raw(
            &client,
            &base,
            &format!("/api/v1/sentry/cameras/{cam}/live/{evil}"),
            Some(&knight),
        )
        .await;
        assert_eq!(r.status(), 404, "{evil}");
    }

    // The viewer cap: this device and one more are fine; a third device is told no.
    assert_eq!(
        raw(&client, &base, &list_path, Some(&phone)).await.status(),
        200
    );
    let third = raw(&client, &base, &list_path, Some(&tablet)).await;
    assert_eq!(third.status(), 429, "two devices at most");
    let (_, status) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/status",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status["viewers"], 2);
    // The cap guards the video, not the owner's grid: snapshots still flow.
    assert_eq!(
        raw(&client, &base, &snap_path, Some(&tablet))
            .await
            .status(),
        200
    );

    // A flood is rate-limited with 429 rather than served.
    let mut limited = false;
    for _ in 0..80 {
        if raw(&client, &base, &list_path, Some(&knight))
            .await
            .status()
            == 429
        {
            limited = true;
            break;
        }
    }
    assert!(limited, "the playlist road must rate-limit a flood");

    // Off: everything closes at once and the ring is gone.
    watch(&client, &base, &knight, &cam, false).await;
    assert_eq!(
        raw(&client, &base, &snap_path, Some(&knight))
            .await
            .status(),
        403
    );
    assert_eq!(
        raw(&client, &base, &list_path, Some(&knight))
            .await
            .status(),
        403
    );
    assert!(!ring.exists());
    core.stop().await;
}
