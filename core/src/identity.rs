use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Identity {
    pub identity: String,
    pub node_name: String,
    pub display_name: String,
}

pub fn load_identity() -> AppResult<Identity> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let username = env::var("USER").unwrap_or_else(|_| "user".to_string());

    let hostname =
        fs::read_to_string("/etc/hostname").unwrap_or_else(|_| "macksie-device".to_string());

    let node_name = match hostname.trim() {
        "" => "macksie-device",
        value => value,
    };

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("identity.json");

    load_or_create_identity(&path, &username, node_name)
}

fn load_or_create_identity(path: &Path, username: &str, node_name: &str) -> AppResult<Identity> {
    if !path.exists() {
        let identity = Identity {
            identity: format!("{username}.macksie.local"),
            node_name: node_name.to_string(),
            display_name: username.to_string(),
        };

        let parent = path
            .parent()
            .ok_or_else(|| format!("Invalid identity path: {}", path.display()))?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

        let text = serde_json::to_string_pretty(&identity)
            .map_err(|error| format!("Could not serialize identity: {error}"))?;

        fs::write(path, format!("{text}\n"))
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

        println!("Created starter identity: {}", path.display());
        return Ok(identity);
    }

    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid identity file {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_and_reloads_starter_identity() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/identity.json");

        let created =
            load_or_create_identity(&path, "maxwell", "megadesk").expect("create identity");

        let loaded = load_or_create_identity(&path, "ignored", "ignored").expect("load identity");

        assert_eq!(created.identity, "maxwell.macksie.local");
        assert_eq!(created.node_name, "megadesk");
        assert_eq!(created.display_name, "maxwell");
        assert_eq!(loaded, created);
    }

    #[test]
    fn corrupted_identity_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("identity.json");

        fs::write(&path, "{broken json").expect("write broken identity");

        let error =
            load_or_create_identity(&path, "maxwell", "megadesk").expect_err("expected error");

        assert!(error.contains("Invalid identity file"));
    }
}
