use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CoreConfig {
    pub listen_address: String,
    pub listen_port: u16,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            listen_address: "127.0.0.1".to_string(),
            listen_port: 7331,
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
    fn corrupted_configuration_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(&path, "{broken json").expect("write broken config");

        let error = load_or_create_core_config(&path).expect_err("expected error");

        assert!(error.contains("Invalid Core configuration"));
    }
}
