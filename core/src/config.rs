use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Debug, Deserialize)]
pub struct CoreConfig {
    pub listen_address: String,
    pub listen_port: u16,
}

pub fn load_core_config() -> CoreConfig {
    let home = env::var("HOME").expect("HOME environment variable is not set");

    let config_path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("core.json");

    let config_text = fs::read_to_string(&config_path).unwrap_or_else(|error| {
        panic!("Could not read {}: {}", config_path.display(), error)
    });

    serde_json::from_str(&config_text).unwrap_or_else(|error| {
        panic!("Invalid core configuration {}: {}", config_path.display(), error)
    })
}
