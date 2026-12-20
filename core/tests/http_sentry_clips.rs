//! Sentry's motion -> event -> clip engine, proven with REAL ffmpeg
//! against the synthetic camera's moving-rectangle paths (no hardware).

mod sentry_support;
use macksie_core::camera_clips::{ClipEngine, ClipStore, Event, clips_root};
use sentry_support::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;

fn read_events(root: &Path, camera: &str) -> Vec<Event> {
    macksie_core::state_seal::read_to_string(root.join(camera).join("index.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn duration_of(path: &Path) -> f64 {
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .expect("ffprobe");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0.0)
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_under(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

#[tokio::test]
async fn a_quiet_scene_and_an_off_camera_write_nothing_to_the_clip_folder() {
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

    // A camera that is OFF while motion plays in front of it...
    let off = add_camera(
        &client,
        &base,
        &knight,
        "Off",
        &synth.rtsp("motion"),
        json!({}),
    )
    .await;
    // ...and a camera that is ON, watching a scene with no motion at all.
    let quiet = add_camera(
        &client,
        &base,
        &knight,
        "Quiet",
        &synth.rtsp("still"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &quiet, true).await;
    wait_state(&client, &base, &knight, &quiet, "live", 30).await;
    tokio::time::sleep(std::time::Duration::from_secs(22)).await;
    assert!(!root.join(&off).exists(), "an off camera never writes");
    assert!(
        !root.join(&quiet).exists(),
        "no motion, no event, no folder: {:?}",
        files_under(&root)
    );
    assert!(read_events(&root, &quiet).is_empty());
    core.stop().await;
}

#[tokio::test]
async fn moving_rectangle_makes_a_clip_with_pre_roll_poster_and_index_entry() {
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

    // /pulse: quiet 0-6 s, motion 6-10 s, quiet after.
    let id = add_camera(
        &client,
        &base,
        &knight,
        "Hall",
        &synth.rtsp("pulse"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &id, true).await;
    wait_state(&client, &base, &knight, &id, "live", 30).await;
    // Measurement hook: mean ffmpeg CPU while live.
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let (_, list) = call(
        &client,
        &base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    let cpu = list["cameras"][0]["cpu_percent"].as_f64();
    eprintln!("MEASURED mean ffmpeg CPU on the synthetic 640x360 stream: {cpu:?} % of one core");
    assert!(cpu.is_some_and(|c| (0.0..400.0).contains(&c)));

    wait_until(80, "one finished clip in the index", || {
        !read_events(&root, &id).is_empty()
    })
    .await;
    let events = read_events(&root, &id);
    assert_eq!(
        events.len(),
        1,
        "one burst of motion = one event: {events:?}"
    );
    let e = &events[0];
    assert!(e.kept && !e.pinned && !e.partial);
    assert_eq!(e.trigger, "motion");
    let cam_dir = root.join(&id);
    let clip = cam_dir.join(e.clip.as_ref().expect("clip"));
    let poster = cam_dir.join(e.poster.as_ref().expect("poster"));
    // Pre-roll: the clip runs longer than the event itself.
    let secs = duration_of(&clip);
    let event_secs = (e.ended_at - e.started_at) as f64;
    assert!(
        secs >= event_secs + 0.5,
        "clip {secs}s vs event {event_secs}s: no pre-roll?"
    );
    assert!(
        secs > 10.0,
        "cooldown + post-roll are inside the clip: {secs}"
    );
    let jpeg = std::fs::read(&poster).expect("poster");
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    assert!(e.size_bytes >= (std::fs::metadata(&clip).unwrap().len()));
    // Private: 0600 files, 0700 folders, dated layout, no staging left.
    use std::os::unix::fs::PermissionsExt;
    for f in [&clip, &poster, &cam_dir.join("index.json")] {
        assert_eq!(
            f.metadata().unwrap().permissions().mode() & 0o777,
            0o600,
            "{f:?}"
        );
    }
    assert_eq!(
        cam_dir.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    let rel = e.clip.as_ref().unwrap();
    assert!(
        rel.starts_with("clips/20") && rel.ends_with(".mp4"),
        "{rel}"
    );
    assert!(
        std::fs::read_dir(cam_dir.join(".staging"))
            .map(|d| d.count())
            .unwrap_or(0)
            == 0,
        "staging is cleaned"
    );
    // Only this event's files exist beneath the camera folder.
    let names: Vec<_> = files_under(&cam_dir)
        .into_iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 3, "clip + poster + index only: {names:?}");
    core.stop().await;
}

#[tokio::test]
async fn off_in_the_middle_of_an_event_finalises_and_keeps_the_clip() {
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
    let ring_root = macksie_core::camera_ingest::ring_root(Some(dir.path()));

    // /motion: the square never stops, so an event begins and keeps going.
    let id = add_camera(
        &client,
        &base,
        &knight,
        "Door",
        &synth.rtsp("motion"),
        json!({}),
    )
    .await;
    watch(&client, &base, &knight, &id, true).await;
    wait_until(60, "an event to be recording", || {
        std::fs::read_dir(root.join(&id).join(".staging"))
            .map(|d| d.count() > 0)
            .unwrap_or(false)
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_secs(6)).await; // let footage accumulate
    assert!(
        read_events(&root, &id).is_empty(),
        "the event is still open"
    );

    let (status, off) = watch(&client, &base, &knight, &id, false).await;
    assert_eq!(status, 200, "{off}");
    // The moment Off returned: the clip is kept, indexed and playable...
    let events = read_events(&root, &id);
    assert_eq!(
        events.len(),
        1,
        "Off mid-event keeps the partial clip: {events:?}"
    );
    assert!(events[0].partial && events[0].kept);
    let clip = root.join(&id).join(events[0].clip.as_ref().unwrap());
    assert!(
        duration_of(&clip) >= 4.0,
        "kept footage plays: {}",
        duration_of(&clip)
    );
    assert!(
        std::fs::read_dir(root.join(&id).join(".staging"))
            .map(|d| d.count())
            .unwrap_or(0)
            == 0
    );
    // ...while everything that existed only because of watching is gone.
    assert!(!ring_root.join(&id).exists());
    assert!(pids_with(&format!("127.0.0.1:{}/motion", synth.port)).is_empty());
    core.stop().await;
}

#[tokio::test]
async fn footage_a_dead_core_left_staged_is_finalised_and_kept_at_the_next_start() {
    if !have_tools() {
        return;
    }
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sentry");
    let staging = root.join("cam-x/.staging/ev-aaaaaaaaaaaa");
    std::fs::create_dir_all(&staging).unwrap();
    for n in 0..2 {
        let ok = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x90:rate=10",
                "-t",
                "2",
                "-c:v",
                "mpeg2video",
                "-f",
                "mpegts",
            ])
            .arg(staging.join(format!("{n:010}.ts")))
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }
    std::fs::write(
        staging.join("meta.json"),
        r#"{"id":"ev-aaaaaaaaaaaa","started_at":1800000000,"trigger":"motion","linked_to":null}"#,
    )
    .unwrap();
    let store = Arc::new(ClipStore::new(root.clone()));
    let _engine = ClipEngine::new(store.clone());
    let events = store.list("cam-x");
    assert_eq!(events.len(), 1);
    assert!(events[0].partial && events[0].kept);
    assert!(
        root.join("cam-x")
            .join(events[0].clip.as_ref().unwrap())
            .is_file()
    );
    assert!(!staging.exists());
}
