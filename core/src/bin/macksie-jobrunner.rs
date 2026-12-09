//! THE JOB RUNNER — Slice C1 (COMPUTE-AND-STORAGE-MARKET.md
//! §1.5 + §3 + §4): the desktop-node service that takes an
//! accepted compute job and runs it INSIDE THE CAGE.
//!
//! The runner is a plain neighbour of the Core, not part of
//! it: it speaks the member roads with the seller's own
//! session token (a lab token in the lab shape), polls for
//! accepted jobs where this member is the seller, and runs
//! ONE job at a time. Its heartbeat stands in the Core's
//! state dir at `jobrunner/heartbeat`, which is how the
//! Core's signed info knows a runner is awake (§3).
//!
//! THE CAGE on this machine (megadesk, checked 2026-11-30):
//! rootless Podman 5.8.9 is present, so the cage is the
//! design's own (§1.5): a rootless container per job with
//! user-namespaced root, NO network (`--network none`), a
//! read-only root filesystem, the job's input mounted
//! read-only, one writable scratch dir for the result,
//! dropped capabilities, `no-new-privileges`, SELinux-labelled
//! mounts (`:z`, Fedora's rule), and systemd-
//! style ceilings carried as Podman limits (2 CPUs, 4 GiB,
//! 128 tasks). The container image carries the reference
//! recipe — whisper.cpp with the base.en model baked in —
//! pre-staged by the seller as their own act (§1.5.5): the
//! job itself never reaches the network to fetch anything.
//!
//! What the cage guarantees: the job's program cannot read
//! the host's home, cannot reach the network, cannot write
//! outside its scratch, and dies at its limits. What it does
//! NOT guarantee, said plainly (§1.4): the seller's machine
//! SEES the job's input — that is what compute means. The
//! cage protects the host from the job; it does not hide the
//! job from the host.
//!
//! Metering (§1.7): wall seconds are measured here, around
//! the cage; CPU seconds are the transcription process's own
//! user+sys time, read inside the cage by `time -p` and
//! written to the scratch — as honest a CPU measure as the
//! cage can give. The audio's length is measured with
//! ffprobe before conversion. The Core hashes the delivered
//! text itself; the runner's word is never the hash.
//!
//! Configuration is the environment, read once at start:
//!   MACKSIE_RUNNER_CORE       the Core's base URL
//!                             (default http://127.0.0.1:7331)
//!   MACKSIE_RUNNER_TOKEN_FILE a file (0600) holding the
//!                             seller's access token
//!   MACKSIE_RUNNER_STATE      the Core's state dir — the
//!                             heartbeat and scratch live
//!                             under its `jobrunner/` room
//!   MACKSIE_RUNNER_IMAGE      the cage image
//!                             (default localhost/macksie-transcribe:base-en)
//!   MACKSIE_RUNNER_POLL_SECS  poll cadence (default 15)

use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Config {
    core: String,
    token: String,
    state: PathBuf,
    image: String,
    poll_secs: u64,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|age| age.as_secs())
        .unwrap_or(0)
}

fn load_config() -> Result<Config, String> {
    let core = std::env::var("MACKSIE_RUNNER_CORE")
        .unwrap_or_else(|_| "http://127.0.0.1:7331".to_string());
    let token_file = std::env::var("MACKSIE_RUNNER_TOKEN_FILE").map_err(|_| {
        "MACKSIE_RUNNER_TOKEN_FILE is not set — the runner needs the seller's token file."
            .to_string()
    })?;
    let token = std::fs::read_to_string(&token_file)
        .map_err(|error| format!("Could not read the runner token file: {error}"))?
        .trim()
        .to_string();
    if token.is_empty() {
        return Err("The runner token file is empty.".to_string());
    }
    let state = std::env::var("MACKSIE_RUNNER_STATE")
        .map(PathBuf::from)
        .map_err(|_| {
            "MACKSIE_RUNNER_STATE is not set — the runner needs the Core's state dir.".to_string()
        })?;
    let image = std::env::var("MACKSIE_RUNNER_IMAGE")
        .unwrap_or_else(|_| "localhost/macksie-transcribe:base-en".to_string());
    let poll_secs = std::env::var("MACKSIE_RUNNER_POLL_SECS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(15);
    Ok(Config {
        core,
        token,
        state,
        image,
        poll_secs,
    })
}

fn heartbeat(config: &Config) {
    let dir = config.state.join("jobrunner");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("heartbeat"), format!("{}\n", now_unix()));
}

fn image_present(config: &Config) -> bool {
    Command::new("podman")
        .args(["image", "exists", &config.image])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

async fn get_json(client: &reqwest::Client, config: &Config, path: &str) -> Result<Value, String> {
    let response = client
        .get(format!("{}{path}", config.core))
        .bearer_auth(&config.token)
        .send()
        .await
        .map_err(|error| format!("The Core did not answer: {error}"))?;
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    if status != 200 {
        return Err(format!("The Core answered {status} for {path}: {value}"));
    }
    Ok(value)
}

async fn post_json(
    client: &reqwest::Client,
    config: &Config,
    path: &str,
    body: Value,
) -> Result<Value, String> {
    let response = client
        .post(format!("{}{path}", config.core))
        .bearer_auth(&config.token)
        .json(&body)
        .send()
        .await
        .map_err(|error| format!("The Core did not answer: {error}"))?;
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    if status != 200 {
        return Err(format!("The Core answered {status} for {path}: {value}"));
    }
    Ok(value)
}

fn run_command(program: &str, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not run {program}: {error}"))
}

/// Measure an audio file's length in seconds with ffprobe.
fn audio_seconds(path: &Path) -> Option<f64> {
    let output = run_command(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            path.to_str()?,
        ],
    )
    .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// Parse `time -p` output (real / user / sys lines) into the
/// CPU seconds the caged process burned: user + sys.
fn parse_cpu_seconds(time_text: &str) -> Option<f64> {
    let mut user = None;
    let mut sys = None;
    for line in time_text.lines() {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next()) {
            (Some("user"), Some(value)) => user = value.parse::<f64>().ok(),
            (Some("sys"), Some(value)) => sys = value.parse::<f64>().ok(),
            _ => {}
        }
    }
    Some(user? + sys?)
}

/// Run one accepted job end to end. Any failure after the
/// running mark is reported to the Core as a plain failure;
/// the scratch is wiped either way (§1.5.6).
async fn run_job(client: &reqwest::Client, config: &Config, job: &Value) -> Result<(), String> {
    let id = job["id"].as_str().ok_or("A job without an id.")?;
    let base = format!("/api/v1/market/compute/jobs/{id}");
    post_json(client, config, &format!("{base}/running"), json!({})).await?;

    let outcome = run_job_caged(client, config, job, &base).await;
    if let Err(reason) = &outcome {
        let _ = post_json(
            client,
            config,
            &format!("{base}/fail"),
            json!({ "reason": format!("The run failed: {reason}") }),
        )
        .await;
    }
    outcome
}

async fn run_job_caged(
    client: &reqwest::Client,
    config: &Config,
    job: &Value,
    base: &str,
) -> Result<(), String> {
    let id = job["id"].as_str().ok_or("A job without an id.")?;
    let scratch = config.state.join("jobrunner").join("scratch").join(id);
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch)
        .map_err(|error| format!("Could not make the job scratch: {error}"))?;
    let work = run_job_inner(client, config, job, base, &scratch).await;
    // Wipe: only the result and the meter leave the cage.
    let _ = std::fs::remove_dir_all(&scratch);
    work
}

async fn run_job_inner(
    client: &reqwest::Client,
    config: &Config,
    job: &Value,
    base: &str,
    scratch: &Path,
) -> Result<(), String> {
    // 1. The input crosses back from the Core's scratch —
    //    assembled and hash-verified by the Core itself.
    let response = client
        .get(format!("{}{base}/input", config.core))
        .bearer_auth(&config.token)
        .send()
        .await
        .map_err(|error| format!("The input did not cross: {error}"))?;
    if response.status().as_u16() != 200 {
        return Err(format!(
            "The input road answered {}.",
            response.status().as_u16()
        ));
    }
    let input = response
        .bytes()
        .await
        .map_err(|error| format!("The input did not cross: {error}"))?;
    let input_path = scratch.join("input.bin");
    std::fs::write(&input_path, &input)
        .map_err(|error| format!("Could not stage the input: {error}"))?;

    // 2. Measure the tape, then make the canonical 16 kHz
    //    mono WAV the recipe listens to.
    let input_seconds = audio_seconds(&input_path)
        .unwrap_or_else(|| job["input_seconds_declared"].as_f64().unwrap_or(0.0));
    let wav_path = scratch.join("input16.wav");
    let convert = run_command(
        "ffmpeg",
        &[
            "-y",
            "-v",
            "error",
            "-i",
            input_path
                .to_str()
                .ok_or("A scratch path that is not text.")?,
            "-ar",
            "16000",
            "-ac",
            "1",
            wav_path
                .to_str()
                .ok_or("A scratch path that is not text.")?,
        ],
    )?;
    if !convert.status.success() {
        return Err("The tape could not be read as audio.".to_string());
    }

    // 3. THE CAGE: rootless Podman, no network, read-only
    //    root and input, scratch-only writes, dropped caps,
    //    no new privileges, 2 CPUs / 4 GiB / 128 tasks.
    let out_dir = scratch.join("out");
    std::fs::create_dir_all(&out_dir)
        .map_err(|error| format!("Could not make the result scratch: {error}"))?;
    let wav_mount = format!("{}:/job/input.wav:ro,z", wav_path.display());
    let out_mount = format!("{}:/job/out:rw,z", out_dir.display());
    let started = Instant::now();
    let run = run_command(
        "podman",
        &[
            "run",
            "--rm",
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--memory",
            "4g",
            "--cpus",
            "2",
            "--pids-limit",
            "128",
            "-v",
            &wav_mount,
            "-v",
            &out_mount,
            &config.image,
        ],
    )?;
    let seconds_wall = started.elapsed().as_secs_f64();
    if !run.status.success() {
        let tail = String::from_utf8_lossy(&run.stderr);
        let tail: String = tail
            .chars()
            .rev()
            .take(300)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!("The cage refused the run: {tail}"));
    }

    // 4. Read the words and the cage's own CPU measure.
    let text = std::fs::read_to_string(out_dir.join("result.txt"))
        .map_err(|error| format!("The cage left no words: {error}"))?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("The cage heard the tape and wrote nothing.".to_string());
    }
    let time_text = std::fs::read_to_string(out_dir.join("time.txt")).unwrap_or_default();
    let seconds_cpu = parse_cpu_seconds(&time_text).unwrap_or(seconds_wall);

    // 5. Deliver. The Core hashes the text itself.
    post_json(
        client,
        config,
        &format!("{base}/deliver"),
        json!({
            "text": text,
            "seconds_wall": seconds_wall,
            "seconds_cpu": seconds_cpu,
            "input_seconds": input_seconds,
            "model": job["model"].as_str().unwrap_or_default(),
        }),
    )
    .await?;
    println!(
        "jobrunner: job {} delivered — wall {:.1}s, cpu {:.1}s, audio {:.1}s",
        job["id"].as_str().unwrap_or("?"),
        seconds_wall,
        seconds_cpu,
        input_seconds
    );
    Ok(())
}

#[tokio::main]
async fn main() {
    let config = match load_config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("jobrunner: {error}");
            std::process::exit(1);
        }
    };
    let client = reqwest::Client::new();
    println!(
        "jobrunner: awake — Core at {}, cage image {}, one job at a time",
        config.core, config.image
    );
    loop {
        heartbeat(&config);
        match poll_once(&client, &config).await {
            Ok(()) => {}
            Err(error) => eprintln!("jobrunner: {error}"),
        }
        tokio::time::sleep(Duration::from_secs(config.poll_secs)).await;
    }
}

async fn poll_once(client: &reqwest::Client, config: &Config) -> Result<(), String> {
    if !image_present(config) {
        eprintln!(
            "jobrunner: the cage image {} is not staged on this node — no jobs will be taken until it is.",
            config.image
        );
        return Ok(());
    }
    let me = get_json(client, config, "/api/v1/accounts/me").await?;
    let my_name = me["account_name"]
        .as_str()
        .ok_or("The Core did not name this runner's member.")?;
    let mine = get_json(client, config, "/api/v1/market/compute/jobs/mine").await?;
    let jobs = mine["jobs"].as_array().cloned().unwrap_or_default();
    // One job at a time per node in C1: the oldest accepted
    // job where this member sells.
    let next = jobs
        .iter()
        .filter(|job| {
            job["seller"].as_str() == Some(my_name) && job["state"].as_str() == Some("accepted")
        })
        .last()
        .cloned();
    if let Some(job) = next {
        run_job(client, config, &job).await?;
    }
    Ok(())
}
