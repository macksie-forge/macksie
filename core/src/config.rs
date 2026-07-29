use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CoreConfig {
    #[serde(default = "default_listen_address")]
    pub listen_address: String,

    #[serde(default = "default_listen_port")]
    pub listen_port: u16,

    #[serde(default)]
    pub lan_enabled: bool,

    #[serde(default = "default_lan_address")]
    pub lan_address: String,

    #[serde(default = "default_lan_port")]
    pub lan_port: u16,

    /// Base URL of the Macksie Directory used for cross-identity federation
    /// (e.g. "https://directory.macksie.com"). Federation is disabled if unset.
    #[serde(default)]
    pub directory_url: Option<String>,

    /// This Core's own externally-reachable address, registered with the
    /// Directory so other identities' Cores can federate messages to it.
    #[serde(default)]
    pub public_address: Option<String>,
}

fn default_listen_address() -> String {
    "127.0.0.1".to_string()
}

fn default_listen_port() -> u16 {
    7331
}

fn default_lan_address() -> String {
    "0.0.0.0".to_string()
}

fn default_lan_port() -> u16 {
    7332
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            listen_address: default_listen_address(),
            listen_port: default_listen_port(),
            lan_enabled: false,
            lan_address: default_lan_address(),
            lan_port: default_lan_port(),
            directory_url: None,
            public_address: None,
        }
    }
}

pub fn load_core_config() -> AppResult<CoreConfig> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("core.json");

    load_or_create_core_config(&path)
}

fn load_or_create_core_config(path: &Path) -> AppResult<CoreConfig> {
    if !path.exists() {
        let config = CoreConfig::default();

        let parent = path
            .parent()
            .ok_or_else(|| format!("Invalid configuration path: {}", path.display()))?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

        let text = serde_json::to_string_pretty(&config)
            .map_err(|error| format!("Could not serialize configuration: {error}"))?;

        fs::write(path, format!("{text}\n"))
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

        println!("Created default configuration: {}", path.display());

        return Ok(config);
    }

    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid Core configuration {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_and_reloads_default_configuration() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/core.json");

        let created = load_or_create_core_config(&path).expect("create config");
        let loaded = load_or_create_core_config(&path).expect("load config");

        assert_eq!(created, CoreConfig::default());
        assert_eq!(loaded, created);
    }

    #[test]
    fn old_configuration_receives_safe_lan_defaults() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(
            &path,
            r#"{
  "listen_address": "127.0.0.1",
  "listen_port": 7331
}"#,
        )
        .expect("write old configuration");

        let loaded = load_or_create_core_config(&path).expect("load config");

        assert!(!loaded.lan_enabled);
        assert_eq!(loaded.lan_address, "0.0.0.0");
        assert_eq!(loaded.lan_port, 7332);
    }

    #[test]
    fn corrupted_configuration_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(&path, "{broken json").expect("write broken config");

        let error = load_or_create_core_config(&path).expect_err("expected error");

        assert!(error.contains("Invalid Core configuration"));
    }
}
