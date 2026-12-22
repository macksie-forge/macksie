use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file},
};
use serde::{Deserialize, Serialize};
use std::{env, fs, path::Path};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Identity {
    pub identity: String,
    pub node_name: String,
    pub display_name: String,
}

pub fn load_identity(base_dir: Option<&Path>) -> AppResult<Identity> {
    let username = env::var("USER").unwrap_or_else(|_| "user".to_string());

    let hostname = crate::state_seal::read_to_string("/etc/hostname")
        .unwrap_or_else(|_| "macksie-device".to_string());

    let node_name = match hostname.trim() {
        "" => "macksie-device",
        value => value,
    };

    let path = state_dir(base_dir)?.join("identity.json");

    load_or_create_identity(&path, &username, node_name)
}

/// TLD for an identity that has not been registered with any Directory.
///
/// A Core must be able to create an identity with no network, no Directory
/// and nobody's permission — that is what local-first means, and it is what
/// makes offline account recovery from removable media possible at all.
/// Minting every new identity under `macksie.com` put every user inside one
/// operator's namespace, which contradicts the charter rule that Kin never
/// becomes a central identity provider.
///
// Every identity is a sovereign node. The Podfather understood this before anyone.
/// `protocol/IDENTITY.md` §2.1 and §2.3 always specified this; the code
/// simply did not implement it.
pub const STARTER_TLD: &str = "local";

/// True for an identity that has not yet been registered with a Directory.
///
/// Callers should use this rather than string-matching a TLD, and should
/// treat it as "cannot federate yet", never as "invalid".
pub fn is_starter_identity(identity: &str) -> bool {
    identity
        .rsplit('.')
        .next()
        .is_some_and(|tld| tld == STARTER_TLD)
}

fn load_or_create_identity(path: &Path, username: &str, node_name: &str) -> AppResult<Identity> {
    if !path.exists() {
        let identity = Identity {
            // Starter identity: offline, unregistered, owned by nobody but
            // this device. It becomes a federated name when the user
            // chooses a Directory — not before, and not by default.
            identity: format!("{username}.macksie.{STARTER_TLD}"),
            node_name: node_name.to_string(),
            display_name: username.to_string(),
        };
        validate_identity_name(&identity.identity)?;

        let parent = path
            .parent()
            .ok_or_else(|| format!("Invalid identity path: {}", path.display()))?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

        let text = serde_json::to_string_pretty(&identity)
            .map_err(|error| format!("Could not serialize identity: {error}"))?;

        write_private_file(path, format!("{text}\n"))?;

        println!("Created starter identity: {}", path.display());
        return Ok(identity);
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let identity: Identity = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid identity file {}: {error}", path.display()))?;
    validate_identity_name(&identity.identity)
        .map_err(|error| format!("Invalid identity file {}: {error}", path.display()))?;
    Ok(identity)
}

pub(crate) fn validate_identity_name(value: &str) -> AppResult<()> {
    if value.is_empty() || value.len() > 253 || !value.is_ascii() {
        return Err("identity must be a non-empty ASCII DNS name".to_string());
    }
    if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Err("identity must use canonical lowercase DNS form".to_string());
    }
    let labels: Vec<_> = value.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|label| {
            label.is_empty()
                || label.len() > 63
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                || label.starts_with('-')
                || label.ends_with('-')
        })
    {
        return Err("identity must use canonical lowercase DNS form".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn a_new_identity_is_a_local_starter_not_a_macksie_com_name() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("identity.json");

        let identity = load_or_create_identity(&path, "maxwell", "megadesk").expect("create");

        assert_eq!(
            identity.identity, "maxwell.macksie.local",
            "a Core must be able to mint an identity with no Directory and \
             nobody's permission; defaulting to macksie.com put every user \
             inside one operator's namespace"
        );
        assert!(is_starter_identity(&identity.identity));
    }

    #[test]
    fn a_registered_identity_is_not_a_starter() {
        assert!(!is_starter_identity("maxwell.macksie.com"));
        assert!(!is_starter_identity("me.example.org"));
        assert!(is_starter_identity("maxwell.macksie.local"));
    }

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

    #[test]
    fn rejects_noncanonical_identity_names() {
        for invalid in [
            "Maxwell.macksie.com",
            "maxwell",
            "bad..example",
            "../maxwell",
        ] {
            assert!(
                validate_identity_name(invalid).is_err(),
                "accepted {invalid}"
            );
        }
        validate_identity_name("maxwell.macksie.com").expect("canonical identity");

        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("identity.json");
        fs::write(
            &path,
            r#"{"identity":"../maxwell","node_name":"node","display_name":"Maxwell"}"#,
        )
        .expect("write identity");
        assert!(load_or_create_identity(&path, "ignored", "ignored").is_err());
    }
}
