use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

#[derive(Debug, Deserialize, Serialize)]
pub struct CoreConfig {
    pub listen_address: String,
    pub listen_port: u16,
}

pub fn load_core_config() -> CoreConfig {
    let home = env::var("HOME").expect("HOME environment variable is not set");

    let config_dir = PathBuf::from(home).join(".config").join("macksie");

    let config_path = config_dir.join("core.json");

    if !config_path.exists() {
        fs::create_dir_all(&config_dir).unwrap_or_else(|error| {
            panic!(
                "Could not create configuration directory {}: {}",
                config_dir.display(),
                error
            )
        });

        let default_config = CoreConfig {
            listen_address: "127.0.0.1".to_string(),
            listen_port: 7331,
        };

        let config_text = serde_json::to_string_pretty(&default_config)
            .expect("Could not serialize default configuration");

        fs::write(&config_path, format!("{config_text}\n")).unwrap_or_else(|error| {
            panic!("Could not create {}: {}", config_path.display(), error)
        });

        println!("Created default configuration: {}", config_path.display());

        return default_config;
    }

    let config_text = fs::read_to_string(&config_path)
        .unwrap_or_else(|error| panic!("Could not read {}: {}", config_path.display(), error));

    serde_json::from_str(&config_text).unwrap_or_else(|error| {
        panic!(
            "Invalid core configuration {}: {}",
            config_path.display(),
            error
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_config_json_round_trip() {
        let original = CoreConfig {
            listen_address: "127.0.0.1".to_string(),
            listen_port: 7331,
        };

        let json = serde_json::to_string(&original).expect("Core configuration should serialize");

        let decoded: CoreConfig =
            serde_json::from_str(&json).expect("Core configuration should deserialize");

        assert_eq!(decoded.listen_address, "127.0.0.1");
        assert_eq!(decoded.listen_port, 7331);
    }
}
