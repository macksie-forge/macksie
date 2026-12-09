//! The `macksie-hands` runner: the Hands service with
//! terminal status output, for headless proof on machines
//! where the desktop app is not installed (DESIGN §9).
//!
//! Usage: macksie-hands [--config PATH] [--size WxH]
//!                      [--lab-key PATH]
//! `--lab-key` uses a FileKey instead of the Secret Service
//! device key — the lab/test-harness door only (DESIGN §5).

use macksie_hands::config::HandsConfig;
use macksie_hands::keys::{FileKey, KeySource, SecretServiceKey};
use macksie_hands::service;

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .split_once('x')
        .ok_or_else(|| "A screen size looks like 1600x900.".to_string())?;
    let w: u32 = w.parse().map_err(|_| "A screen size looks like 1600x900.".to_string())?;
    let h: u32 = h.parse().map_err(|_| "A screen size looks like 1600x900.".to_string())?;
    Ok((w, h))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path: Option<std::path::PathBuf> = None;
    let mut size_arg: Option<(u32, u32)> = None;
    let mut lab_key: Option<std::path::PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                i += 1;
                config_path = args.get(i).map(std::path::PathBuf::from);
            }
            "--size" => {
                i += 1;
                match args.get(i).map(|s| parse_size(s)) {
                    Some(Ok(sz)) => size_arg = Some(sz),
                    _ => {
                        eprintln!("hands: a screen size looks like 1600x900, as in --size 1600x900");
                        std::process::exit(2);
                    }
                }
            }
            "--lab-key" => {
                i += 1;
                lab_key = args.get(i).map(std::path::PathBuf::from);
            }
            other => {
                eprintln!("hands: I do not know the option {other}. Use --config PATH, --size WxH, or --lab-key PATH.");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let config = match &config_path {
        Some(p) => HandsConfig::load_from(p),
        None => HandsConfig::load(),
    };
    let config = match config {
        Ok(c) => c,
        Err(e) => {
            eprintln!("hands: {e}");
            std::process::exit(1);
        }
    };
    let size = size_arg
        .or(config.screen_size.map(|[w, h]| (w, h)))
        .unwrap_or((1920, 1080));

    let result = if let Some(path) = lab_key {
        let key = FileKey::new(path);
        run_with(&config, size, &key).await
    } else {
        let key = SecretServiceKey;
        run_with(&config, size, &key).await
    };
    if let Err(e) = result {
        eprintln!("hands: {e}");
        std::process::exit(1);
    }
}

async fn run_with(
    config: &HandsConfig,
    size: (u32, u32),
    key: &dyn KeySource,
) -> Result<(), String> {
    // Fail early with a plain-words reason if there is no key.
    let _ = key.spki_b64()?;
    service::run(config.clone(), size, key).await
}
