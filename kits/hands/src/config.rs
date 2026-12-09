//! Hands settings (DESIGN §2/§5/§9).
//!
//! Settings rest in `$XDG_CONFIG_HOME/macksie/hands.json`
//! (default `~/.config/macksie/hands.json`), written with mode
//! 0600 because the file holds restore tokens. Restore tokens
//! are opaque strings (DESIGN §7 rule 5): stored verbatim,
//! never parsed, keyed per role + peer as `"<role>:<peer name>"`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// What this machine does in Hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// This machine's keyboard and mouse drive the others.
    Host,
    /// This machine is driven by the host.
    Guest,
    /// Hands is off on this machine.
    Off,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Host => "host",
            Role::Guest => "guest",
            Role::Off => "off",
        }
    }
}

fn default_port() -> u16 {
    7339
}

/// One other computer this machine may talk to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    /// The computer's name (matches its device-key identity).
    pub name: String,
    /// LAN or tailnet address (IP or tailnet name).
    pub address: String,
    /// Hands port; 7339 unless changed.
    #[serde(default = "default_port")]
    pub port: u16,
    /// The peer's device public key, SPKI base64 (the Core format).
    pub spki_b64: String,
    /// The peer's Core device id, when known.
    #[serde(default)]
    pub device_id: Option<String>,
}

impl Peer {
    pub fn socket_addr(&self) -> String {
        format!("{}:{}", self.address, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandsConfig {
    /// This machine's name.
    pub name: String,
    /// This machine's role: host, guest, or off.
    #[serde(default = "default_role")]
    pub role: Role,
    /// The row of screens, left to right, as machine names.
    #[serde(default)]
    pub screens: Vec<String>,
    /// The computers this machine trusts and may talk to.
    #[serde(default)]
    pub peers: Vec<Peer>,
    /// Whether the clipboard follows the pointer.
    #[serde(default = "default_true")]
    pub clipboard_enabled: bool,
    /// Portal restore tokens, opaque, keyed `"<role>:<peer name>"`.
    #[serde(default)]
    pub restore_tokens: HashMap<String, String>,
    /// This machine's logical desktop size `[width, height]`,
    /// when the runner is used without a screen backend.
    #[serde(default)]
    pub screen_size: Option<[u32; 2]>,
}

fn default_role() -> Role {
    Role::Off
}
fn default_true() -> bool {
    true
}

pub fn machine_name() -> String {
    if let Ok(name) = std::fs::read_to_string("/etc/hostname") {
        let name = name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
    }
    if let Ok(name) = std::env::var("HOSTNAME") {
        if !name.trim().is_empty() {
            return name.trim().to_string();
        }
    }
    "This computer".to_string()
}

impl Default for HandsConfig {
    /// Defaults carry a plain-words example shape: this machine
    /// alone in the row, Hands off, no peers yet.
    fn default() -> Self {
        let name = machine_name();
        HandsConfig {
            screens: vec![name.clone()],
            name,
            role: Role::Off,
            peers: Vec::new(),
            clipboard_enabled: true,
            restore_tokens: HashMap::new(),
            screen_size: None,
        }
    }
}

impl HandsConfig {
    /// The path settings live at:
    /// `$XDG_CONFIG_HOME/macksie/hands.json`, falling back to
    /// `~/.config/macksie/hands.json`.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| {
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("~"));
                home.join(".config")
            });
        base.join("macksie").join("hands.json")
    }

    /// Loads settings from `path`. A missing file is not an
    /// error: it answers the defaults.
    pub fn load_from(path: &std::path::Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| format!("Your Hands settings at {} do not read true: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("Your Hands settings at {} could not be read: {e}", path.display())),
        }
    }

    pub fn load() -> Result<Self, String> {
        Self::load_from(&Self::default_path())
    }

    /// Saves settings to `path` with mode 0600 (restore tokens
    /// live in this file).
    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("The Hands settings folder could not be made: {e}"))?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Your Hands settings could not be written down: {e}"))?;
        write_0600(path, text.as_bytes())
            .map_err(|e| format!("Your Hands settings at {} could not be saved: {e}", path.display()))
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::default_path())
    }

    pub fn peer(&self, name: &str) -> Option<&Peer> {
        self.peers.iter().find(|p| p.name == name)
    }

    /// The restore-token map key for a role + peer pair.
    pub fn token_key(role: Role, peer_name: &str) -> String {
        format!("{}:{}", role.as_str(), peer_name)
    }

    pub fn restore_token(&self, role: Role, peer_name: &str) -> Option<&str> {
        self.restore_tokens
            .get(&Self::token_key(role, peer_name))
            .map(|s| s.as_str())
    }

    pub fn set_restore_token(&mut self, role: Role, peer_name: &str, token: String) {
        self.restore_tokens
            .insert(Self::token_key(role, peer_name), token);
    }
}

pub(crate) fn write_0600(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(bytes)?;
        // Tighten permissions even if the file already existed looser.
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> HandsConfig {
        let mut c = HandsConfig {
            name: "megadesk".into(),
            role: Role::Host,
            screens: vec!["megadesk".into(), "minidesk".into()],
            peers: vec![Peer {
                name: "minidesk".into(),
                address: "192.168.1.239".into(),
                port: 7339,
                spki_b64: "AAAA".into(),
                device_id: Some("dev-1".into()),
            }],
            clipboard_enabled: true,
            restore_tokens: HashMap::new(),
            screen_size: Some([1600, 900]),
        };
        c.set_restore_token(Role::Guest, "megadesk", "opaque-token".into());
        c
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("hands-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hands.json");
        let c = sample();
        c.save_to(&path).unwrap();
        let back = HandsConfig::load_from(&path).unwrap();
        assert_eq!(c, back);
        assert_eq!(back.restore_token(Role::Guest, "megadesk"), Some("opaque-token"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = std::env::temp_dir().join("hands-no-such-file-xyz.json");
        let c = HandsConfig::load_from(&path).unwrap();
        assert_eq!(c.role, Role::Off);
        assert!(c.clipboard_enabled);
        assert_eq!(c.screens, vec![c.name.clone()]);
        assert!(c.peers.is_empty());
    }

    #[test]
    fn peer_port_defaults_to_7339() {
        let c: HandsConfig = serde_json::from_str(
            r#"{"name":"a","peers":[{"name":"b","address":"10.0.0.2","spki_b64":"AAAA"}]}"#,
        )
        .unwrap();
        assert_eq!(c.peers[0].port, 7339);
        assert_eq!(c.peers[0].device_id, None);
        assert_eq!(c.role, Role::Off);
    }
}
