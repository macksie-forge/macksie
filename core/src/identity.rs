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
    let username = env::var("USER").unwrap_or_else(|_| "user".to_string());

    let config_dir = PathBuf::from(home)
        .join(".config")
        .join("macksie");

    let identity_path = config_dir.join("identity.json");

    if !identity_path.exists() {
        fs::create_dir_all(&config_dir).unwrap_or_else(|error| {
            panic!(
                "Could not create configuration directory {}: {}",
                config_dir.display(),
                error
            )
        });

        let node_name = fs::read_to_string("/etc/hostname")
            .unwrap_or_else(|_| "macksie-device".to_string())
            .trim()
            .to_string();

        let identity = Identity {
            identity: format!("{username}.macksie.local"),
            node_name,
            display_name: username,
        };

        let identity_text = serde_json::to_string_pretty(&identity)
            .expect("Could not serialize default identity");

        fs::write(&identity_path, format!("{identity_text}\n"))
            .unwrap_or_else(|error| {
                panic!(
                    "Could not create {}: {}",
                    identity_path.display(),
                    error
                )
            });

        println!(
            "Created starter identity: {}",
            identity_path.display()
        );

        return identity;
    }

    let identity_text = fs::read_to_string(&identity_path).unwrap_or_else(|error| {
        panic!("Could not read {}: {}", identity_path.display(), error)
    });

    serde_json::from_str(&identity_text).unwrap_or_else(|error| {
        panic!(
            "Invalid identity file {}: {}",
            identity_path.display(),
            error
        )
    })
}
