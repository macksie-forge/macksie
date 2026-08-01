//! Typed cross-module resource references and shared evidence vocabulary.
//!
//! Modules exchange references, never direct storage access. A reference says
//! what an object is and who owns it; Kin still decides whether a caller may
//! read content or perform an action.

use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

const SCHEME: &str = "macksie:";
const MAX_COMPONENT_BYTES: usize = 256;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceState {
    Local,
    Queued,
    Delivered,
    Synced,
    Verified,
    Degraded,
    Offline,
    Revoked,
    Unknown,
    Failed,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MacksieResourceRef {
    pub module: String,
    pub owner_identity: String,
    pub resource_id: String,
    pub version: u64,
}

impl MacksieResourceRef {
    pub fn new(
        module: impl Into<String>,
        owner_identity: impl Into<String>,
        resource_id: impl Into<String>,
        version: u64,
    ) -> Result<Self, String> {
        let reference = Self {
            module: module.into(),
            owner_identity: owner_identity.into(),
            resource_id: resource_id.into(),
            version,
        };
        reference.validate()?;
        Ok(reference)
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_slug("module", &self.module)?;
        validate_identity(&self.owner_identity)?;
        validate_resource_id(&self.resource_id)?;
        if self.version == 0 {
            return Err("Resource version must be at least 1".to_string());
        }
        Ok(())
    }
}

impl fmt::Display for MacksieResourceRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{SCHEME}{}/{}/{}@{}",
            self.module, self.owner_identity, self.resource_id, self.version
        )
    }
}

impl FromStr for MacksieResourceRef {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let body = value
            .strip_prefix(SCHEME)
            .ok_or_else(|| "Resource reference must begin with macksie:".to_string())?;
        let (unversioned, version_text) = body
            .rsplit_once('@')
            .ok_or_else(|| "Resource reference is missing @version".to_string())?;
        let version = version_text
            .parse::<u64>()
            .map_err(|_| "Resource version must be an integer".to_string())?;
        let mut parts = unversioned.splitn(3, '/');
        let module = parts.next().unwrap_or_default();
        let owner_identity = parts.next().unwrap_or_default();
        let resource_id = parts.next().unwrap_or_default();
        Self::new(module, owner_identity, resource_id, version)
    }
}

impl Serialize for MacksieResourceRef {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for MacksieResourceRef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

fn validate_slug(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 48 {
        return Err(format!("{label} must contain 1 to 48 bytes"));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(format!(
            "{label} must use lowercase letters, digits, or hyphens"
        ));
    }
    Ok(())
}

fn validate_identity(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > MAX_COMPONENT_BYTES
        || value.starts_with('.')
        || value.ends_with('.')
        || !value.contains('.')
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return Err("Owner identity is not a valid portable identity".to_string());
    }
    Ok(())
}

fn validate_resource_id(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_COMPONENT_BYTES {
        return Err("Resource ID must contain 1 to 256 bytes".to_string());
    }
    if value.starts_with('/')
        || value.ends_with('/')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || !value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b':')
        })
    {
        return Err("Resource ID is not canonical or contains traversal".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_reference_round_trips_as_string_and_json() {
        let reference =
            MacksieResourceRef::new("harp", "maxwell.macksie.com", "track/neon-drift", 3).unwrap();
        assert_eq!(
            reference.to_string(),
            "macksie:harp/maxwell.macksie.com/track/neon-drift@3"
        );
        assert_eq!(
            reference.to_string().parse::<MacksieResourceRef>().unwrap(),
            reference
        );
        let json = serde_json::to_string(&reference).unwrap();
        assert_eq!(
            serde_json::from_str::<MacksieResourceRef>(&json).unwrap(),
            reference
        );
    }

    #[test]
    fn traversal_ambiguous_versions_and_invalid_identity_fail_closed() {
        for invalid in [
            "macksie:vault/maxwell.macksie.com/../keys@1",
            "macksie:vault/maxwell.macksie.com/file@0",
            "macksie:Vault/maxwell.macksie.com/file@1",
            "macksie:vault/maxwell/file@1",
            "https://maxwell.macksie.com/vault/file",
        ] {
            assert!(
                invalid.parse::<MacksieResourceRef>().is_err(),
                "accepted {invalid}"
            );
        }
    }

    #[test]
    fn evidence_states_have_one_shared_wire_vocabulary() {
        assert_eq!(
            serde_json::to_string(&EvidenceState::Delivered).unwrap(),
            "\"delivered\""
        );
        assert_eq!(
            serde_json::to_string(&EvidenceState::Revoked).unwrap(),
            "\"revoked\""
        );
        assert_eq!(
            serde_json::to_string(&EvidenceState::Unknown).unwrap(),
            "\"unknown\""
        );
    }
}
