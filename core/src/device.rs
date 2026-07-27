use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Device {
    pub device_id: Uuid,
    pub device_name: String,
    pub device_type: String,
}

pub fn load_device() -> AppResult<Device> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let hostname =
        fs::read_to_string("/etc/hostname").unwrap_or_else(|_| "macksie-device".to_string());

    let device_name = match hostname.trim() {
        "" => "macksie-device",
        value => value,
    };

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("device.json");

    load_or_create_device(&path, device_name, "linux-desktop")
}

fn load_or_create_device(path: &Path, device_name: &str, device_type: &str) -> AppResult<Device> {
    if path.exists() {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

        return serde_json::from_str(&text)
            .map_err(|error| format!("Invalid device file {}: {error}", path.display()));
    }

    let device = Device {
        device_id: Uuid::new_v4(),
        device_name: device_name.to_string(),
        device_type: device_type.to_string(),
    };

    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid device path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&device)
        .map_err(|error| format!("Could not serialize device: {error}"))?;

    fs::write(path, format!("{text}\n"))
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    println!("Created permanent device identity: {}", path.display());

    Ok(device)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_and_reloads_same_device_id() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/device.json");

        let created =
            load_or_create_device(&path, "megadesk", "linux-desktop").expect("create device");

        let loaded = load_or_create_device(&path, "ignored", "ignored").expect("reload device");

        assert_eq!(loaded, created);
        assert_eq!(created.device_name, "megadesk");
        assert_eq!(created.device_type, "linux-desktop");
        assert!(!created.device_id.is_nil());
    }

    #[test]
    fn corrupted_device_file_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("device.json");

        fs::write(&path, "{broken json").expect("write broken device");

        let error =
            load_or_create_device(&path, "megadesk", "linux-desktop").expect_err("expected error");

        assert!(error.contains("Invalid device file"));
    }
}
