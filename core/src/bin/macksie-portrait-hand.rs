//! THE PORTRAIT HAND — Teddy Quest §2, the portrait making's
//! working half: a plain neighbour of the Core, not part of
//! it. It speaks the three portrait roads
//! (`/api/v1/teddy/portrait-queue`, `portrait-source`,
//! `portrait-fulfill`) under the bridge word — the node's own
//! operator word — read from a 0600 file the operator names,
//! never from argv, never printed.
//!
//! The hand's three acts mirror the making itself:
//!
//!   list                          the queued asks, oldest
//!                                 first, each with the
//!                                 photograph it is made from;
//!   source <owner> <id> <file>    take one ask's source
//!                                 photograph and write its
//!                                 bytes to <file>. The Core
//!                                 releases a photograph only
//!                                 after the house's first
//!                                 look has read it: one it
//!                                 cannot read, or one where a
//!                                 person may stand, is HELD
//!                                 in the store and this
//!                                 command answers with the
//!                                 held words (exit 3) and
//!                                 writes nothing — a maker is
//!                                 never fed a photograph of
//!                                 a person;
//!   fulfill <owner> <id> <file>   land a made portrait from
//!                                 <file> (a PNG or a JPEG)
//!                                 through the Library's door,
//!                                 under the maker's name.
//!
//! Between `source` and `fulfill` stands the making itself,
//! which is the operator's own machinery — the house's media
//! hand today, the Fair's Imagine class or an on-device model
//! when they land (§2). This bin is the road between the
//! queue and whatever makes the art; it generates nothing
//! itself and pretends to nothing more.
//!
//! Configuration is the environment, read once at start:
//!   MACKSIE_PORTRAIT_CORE       the Core's base URL
//!                               (default http://127.0.0.1:7331)
//!   MACKSIE_PORTRAIT_WORD_FILE  a file (0600) holding the
//!                               bridge word (required)
//!   MACKSIE_PORTRAIT_MAKER      the maker's name, as it
//!                               stands on the record
//!                               (default "the portrait hand")

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::path::Path;

struct Config {
    core: String,
    word: String,
    maker: String,
}

fn load_config() -> Result<Config, String> {
    let core = std::env::var("MACKSIE_PORTRAIT_CORE")
        .unwrap_or_else(|_| "http://127.0.0.1:7331".to_string());
    let word_file = std::env::var("MACKSIE_PORTRAIT_WORD_FILE").map_err(|_| {
        "MACKSIE_PORTRAIT_WORD_FILE is not set — the hand needs the bridge word's file."
            .to_string()
    })?;
    let word = std::fs::read_to_string(&word_file)
        .map_err(|error| format!("Could not read the bridge word file: {error}"))?
        .trim()
        .to_string();
    if word.is_empty() {
        return Err("The bridge word file is empty.".to_string());
    }
    let maker = std::env::var("MACKSIE_PORTRAIT_MAKER")
        .unwrap_or_else(|_| "the portrait hand".to_string());
    Ok(Config { core, word, maker })
}

async fn get_json(
    client: &reqwest::Client,
    config: &Config,
    path: &str,
) -> Result<Value, String> {
    let response = client
        .get(format!("{}{path}", config.core))
        .header("x-bridge-secret", &config.word)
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
        .header("x-bridge-secret", &config.word)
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

/// Percent-encode one query value: the owner names and ids
/// that ride the source road's query are plain, but the hand
/// does not trust them to stay that way.
fn query_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

async fn run() -> Result<i32, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = load_config()?;
    let client = reqwest::Client::new();
    match args.first().map(String::as_str) {
        Some("list") => {
            let answer = get_json(&client, &config, "/api/v1/teddy/portrait-queue").await?;
            let work = answer["work"].as_array().cloned().unwrap_or_default();
            if work.is_empty() {
                println!("No portrait asks stand queued.");
            }
            for item in &work {
                println!(
                    "{} {} {} (from {}, asked at {})",
                    item["owner"].as_str().unwrap_or(""),
                    item["id"].as_str().unwrap_or(""),
                    item["name"].as_str().unwrap_or(""),
                    item["source_path"].as_str().unwrap_or(""),
                    item["queued_at"],
                );
            }
            Ok(0)
        }
        Some("source") => {
            let (owner, id, out) = (
                args.get(1).ok_or("Usage: macksie-portrait-hand source <owner> <id> <out-file>")?,
                args.get(2).ok_or("Usage: macksie-portrait-hand source <owner> <id> <out-file>")?,
                args.get(3).ok_or("Usage: macksie-portrait-hand source <owner> <id> <out-file>")?,
            );
            let path = format!(
                "/api/v1/teddy/portrait-source?owner={}&id={}",
                query_value(owner),
                query_value(id)
            );
            let answer = get_json(&client, &config, &path).await?;
            if answer["held"] == Value::Bool(true) {
                // Held: the words are the answer, and no bytes
                // were released — nothing is written.
                println!(
                    "Held: {}",
                    answer["reason"].as_str().unwrap_or("the house held this ask")
                );
                return Ok(3);
            }
            let data = answer["data"]
                .as_str()
                .ok_or("The Core answered without the photograph's bytes.")?;
            let bytes = STANDARD
                .decode(data)
                .map_err(|error| format!("The photograph's bytes would not read: {error}"))?;
            std::fs::write(Path::new(out), &bytes)
                .map_err(|error| format!("The photograph would not rest at {out}: {error}"))?;
            println!(
                "{} ({} bytes, from {})",
                out,
                bytes.len(),
                answer["source_path"].as_str().unwrap_or("")
            );
            Ok(0)
        }
        Some("fulfill") => {
            let (owner, id, file) = (
                args.get(1).ok_or("Usage: macksie-portrait-hand fulfill <owner> <id> <portrait-file>")?,
                args.get(2).ok_or("Usage: macksie-portrait-hand fulfill <owner> <id> <portrait-file>")?,
                args.get(3).ok_or("Usage: macksie-portrait-hand fulfill <owner> <id> <portrait-file>")?,
            );
            let bytes = std::fs::read(Path::new(file))
                .map_err(|error| format!("The portrait at {file} would not read: {error}"))?;
            let answer = post_json(
                &client,
                &config,
                "/api/v1/teddy/portrait-fulfill",
                json!({
                    "owner": owner,
                    "id": id,
                    "maker": config.maker,
                    "data": STANDARD.encode(&bytes),
                }),
            )
            .await?;
            let portrait = &answer["specimen"]["portrait"];
            println!(
                "{} for {} stands {} (maker {}, making {})",
                portrait["path"].as_str().unwrap_or(""),
                answer["specimen"]["name"].as_str().unwrap_or(""),
                portrait["state"].as_str().unwrap_or(""),
                portrait["maker"].as_str().unwrap_or(""),
                portrait["makes"],
            );
            Ok(0)
        }
        _ => Err(
            "Usage: macksie-portrait-hand <list|source <owner> <id> <out-file>|fulfill <owner> <id> <portrait-file>>"
                .to_string(),
        ),
    }
}

#[tokio::main]
async fn main() {
    match run().await {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("The portrait hand failed: {error}");
            std::process::exit(1);
        }
    }
}
