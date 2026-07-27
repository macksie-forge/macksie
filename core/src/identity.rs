use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Identity {
    pub identity: String,
    pub node_name: String,
    pub display_name: String,
}

pub fn load_identity() -> Identity {
    let home = env::var("HOME").expect("HOME environment variable is not set");

    let config_path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("identity.json");

    let config_text = fs::read_to_string(&config_path).unwrap_or_else(|error| {
        panic!("Could not read {}: {}", config_path.display(), error)
    });

    serde_json::from_str(&config_text).unwrap_or_else(|error| {
        panic!("Invalid identity file {}: {}", config_path.display(), error)
    })
}
