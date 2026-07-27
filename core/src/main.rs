use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

#[derive(Debug, Deserialize, Serialize)]
struct Identity {
    identity: String,
    node_name: String,
    display_name: String,
}

fn main() {
    let home = env::var("HOME").expect("HOME environment variable is not set");

    let config_path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("identity.json");

    let config_text = fs::read_to_string(&config_path).unwrap_or_else(|error| {
        panic!("Could not read {}: {}", config_path.display(), error)
    });

    let identity: Identity = serde_json::from_str(&config_text).unwrap_or_else(|error| {
        panic!("Invalid identity file {}: {}", config_path.display(), error)
    });

    println!("Macksie Core 0.0.1");
    println!("Identity: {}", identity.identity);
    println!("Display name: {}", identity.display_name);
    println!("Node: {}", identity.node_name);
}
