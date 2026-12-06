use crate::delegation::{DeviceDelegationV1, verify_device_delegation};
use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const REGISTRATION_FRESHNESS_SECONDS: u64 = 300;
const ENTRY_LIVE_SECONDS: u64 = 900;
const MAX_IDENTITY_BYTES: usize = 253;
const MAX_DEVICE_ID_BYTES: usize = 128;
const MAX_ADDRESS_BYTES: usize = 2048;
const MAX_ENTRIES_DEFAULT: usize = 100_000;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DirectoryRegistration {
    pub protocol_version: u8,
    pub identity: String,
    /// Which of this identity's devices is registering. The ID selects an
    /// endpoint record; it does not establish a new signing authority.
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    #[serde(default)]
    pub tls_certificate_sha256: Option<String>,
    #[serde(default)]
    pub device_delegation: Option<DeviceDelegationV1>,
    pub registered_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeviceListRequest {
    pub protocol_version: u8,
    pub identity: String,
    pub requesting_device_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DirectoryEntry {
    pub identity: String,
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    #[serde(default)]
    pub tls_certificate_sha256: Option<String>,
    #[serde(default)]
    pub device_delegation: Option<DeviceDelegationV1>,
    /// Timestamp covered by the device signature. Kept separately from
    /// `last_seen_unix` so a captured older registration cannot roll an
    /// address or certificate pin back while still inside the skew window.
    #[serde(default)]
    pub registration_unix: u64,
    pub last_seen_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct DirectoryFile {
    entries: Vec<DirectoryEntry>,
}

#[derive(Serialize)]
struct RegistrationProofV1<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    registered_at_unix: u64,
}

#[derive(Serialize)]
struct RegistrationProofV2<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    tls_certificate_sha256: &'a str,
    registered_at_unix: u64,
}

#[derive(Serialize)]
struct RegistrationProofV3<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    tls_certificate_sha256: &'a str,
    device_delegation: &'a DeviceDelegationV1,
    registered_at_unix: u64,
}

#[derive(Serialize)]
struct DeviceListProofV1<'a> {
    protocol_version: u8,
    identity: &'a str,
    requesting_device_id: &'a str,
    requested_at_unix: u64,
}

fn device_list_proof(request: &DeviceListRequest) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&DeviceListProofV1 {
        protocol_version: request.protocol_version,
        identity: &request.identity,
        requesting_device_id: &request.requesting_device_id,
        requested_at_unix: request.requested_at_unix,
    })
    .map_err(|error| format!("Could not serialize device-list proof: {error}"))
}

pub struct Directory {
    path: PathBuf,
    entries: Mutex<HashMap<(String, String), DirectoryEntry>>,
    trusted_identity_keys: HashMap<String, String>,
    allow_tofu: bool,
}

pub fn load_directory() -> AppResult<Directory> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("directory.json");

    let allow_tofu = env::var("DIRECTORY_ALLOW_TOFU")
        .ok()
        .is_some_and(|value| matches!(value.as_str(), "1" | "true" | "yes"));
    let trusted_identity_keys = match env::var("DIRECTORY_IDENTITY_KEYS_PATH") {
        Ok(value) => load_identity_keys(Path::new(&value))?,
        Err(_) => HashMap::new(),
    };
    Directory::load_from_path_with_trust(path, trusted_identity_keys, allow_tofu)
}

impl Directory {
    #[cfg(test)]
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        Self::load_from_path_with_trust(path, HashMap::new(), true)
    }

    fn load_from_path_with_trust(
        path: PathBuf,
        trusted_identity_keys: HashMap<String, String>,
        allow_tofu: bool,
    ) -> AppResult<Self> {
        let entries = load_entries(&path)?;
        let mut indexed_entries = HashMap::with_capacity(entries.len());
        let mut persisted_identity_keys: HashMap<String, String> = HashMap::new();
        for entry in entries {
            validate_identity(&entry.identity)?;
            validate_device_id(&entry.device_id)?;
            validate_address(&entry.address)?;
            validate_public_key(&entry.public_key, &entry.identity)?;
            let fingerprint = entry.tls_certificate_sha256.as_deref().ok_or_else(|| {
                format!(
                    "persisted Directory entry for {} lacks a protocol-v2 TLS fingerprint",
                    entry.identity
                )
            })?;
            validate_tls_fingerprint(fingerprint)?;

            validate_persisted_authority(
                &entry,
                &trusted_identity_keys,
                allow_tofu,
                &mut persisted_identity_keys,
            )?;

            let key = (entry.identity.clone(), entry.device_id.clone());
            if indexed_entries.insert(key, entry).is_some() {
                return Err(
                    "persisted Directory contains a duplicate identity/device record".to_string(),
                );
            }
        }

        Ok(Self {
            path,
            entries: Mutex::new(indexed_entries),
            trusted_identity_keys,
            allow_tofu,
        })
    }

    /// Registers or refreshes one of an identity's devices. The first
    /// registration for an identity establishes its signing key. Every
    /// device under that identity must use the same key until Kin defines a
    /// separate, explicit device-key delegation proof. Scoping trust only to
    /// `(identity, device_id)` would let an attacker invent a fresh device ID
    /// under somebody else's identity and become its newest lookup result.
    pub fn register(&self, request: DirectoryRegistration) -> AppResult<DirectoryEntry> {
        if !matches!(request.protocol_version, 2 | 3) {
            return Err(
                "directory registration requires protocol v2 or v3 with pinned TLS".to_string(),
            );
        }

        match (
            request.protocol_version,
            request.tls_certificate_sha256.as_deref(),
        ) {
            (2 | 3, Some(fingerprint)) => {
                validate_tls_fingerprint(fingerprint)?;
                if !request.address.starts_with("https://") {
                    return Err("pinned TLS registration requires an https:// address".to_string());
                }
            }
            (2 | 3, None) => {
                return Err("directory protocol v2/v3 requires a TLS fingerprint".to_string());
            }
            _ => unreachable!("registration version checked above"),
        }

        validate_identity(&request.identity)?;
        validate_device_id(&request.device_id)?;
        validate_address(&request.address)?;
        validate_public_key(&request.public_key, &request.identity)?;

        let now = now_unix()?;
        let skew = now.abs_diff(request.registered_at_unix);

        if skew > REGISTRATION_FRESHNESS_SECONDS {
            return Err("registered_at_unix is too far from the server clock".to_string());
        }

        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        let key = (request.identity.clone(), request.device_id.clone());

        let max_entries: usize = env::var("DIRECTORY_MAX_ENTRIES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(MAX_ENTRIES_DEFAULT);

        if !entries.contains_key(&key) && entries.len() >= max_entries {
            return Err(format!("directory is full (max {max_entries} devices)"));
        }

        validate_registration_authority(
            &request,
            &entries,
            &self.trusted_identity_keys,
            self.allow_tofu,
            now,
        )?;

        if let Some(existing) = entries.get(&key)
            && request.registered_at_unix < existing.registration_unix
        {
            return Err("registration timestamp would roll device state backward".to_string());
        }
        if let Some(existing) = entries.get(&key)
            && request.registered_at_unix == existing.registration_unix
            && (request.address != existing.address
                || request.tls_certificate_sha256 != existing.tls_certificate_sha256)
        {
            return Err("same registration timestamp conflicts with existing state".to_string());
        }
        validate_device_epoch(entries.get(&key), &request)?;

        verify_registration(&request, &request.public_key)?;

        let entry = DirectoryEntry {
            identity: request.identity.clone(),
            device_id: request.device_id,
            address: request.address,
            public_key: request.public_key,
            tls_certificate_sha256: request.tls_certificate_sha256,
            device_delegation: request.device_delegation,
            registration_unix: request.registered_at_unix,
            last_seen_unix: now,
        };

        let mut next_entries = entries.clone();
        next_entries.insert(key, entry.clone());
        let snapshot: Vec<DirectoryEntry> = next_entries.values().cloned().collect();
        save_entries(&self.path, &snapshot)?;
        *entries = next_entries;

        Ok(entry)
    }

    /// Returns the identity's most recently seen device — used for
    /// cross-identity federation delivery, where any one reachable device
    /// is a reasonable delivery target.
    pub fn lookup(&self, identity: &str) -> AppResult<Option<DirectoryEntry>> {
        validate_identity(identity)?;
        let entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        let now = now_unix()?;
        Ok(entries
            .values()
            .filter(|entry| entry.identity == identity)
            .filter(|entry| entry_is_live(entry, now))
            .max_by_key(|entry| entry.last_seen_unix)
            .cloned())
    }

    /// Returns every currently-registered device for an identity — used for
    /// same-identity multi-device sync, where each of a person's own
    /// devices needs to know about all the others.
    pub fn list_devices(&self, request: &DeviceListRequest) -> AppResult<Vec<DirectoryEntry>> {
        if request.protocol_version != 1 {
            return Err("unsupported device-list protocol version".to_string());
        }
        validate_identity(&request.identity)?;
        validate_device_id(&request.requesting_device_id)?;
        let now = now_unix()?;
        if now.abs_diff(request.requested_at_unix) > REGISTRATION_FRESHNESS_SECONDS {
            return Err("requested_at_unix is too far from the server clock".to_string());
        }
        let entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        let requester = entries
            .get(&(
                request.identity.clone(),
                request.requesting_device_id.clone(),
            ))
            .filter(|entry| entry_is_live(entry, now))
            .ok_or_else(|| "requesting device is not currently registered".to_string())?;
        verify_device_list_request(request, &requester.public_key)?;

        let mut devices: Vec<_> = entries
            .values()
            .filter(|entry| entry.identity == request.identity)
            .filter(|entry| entry_is_live(entry, now))
            .cloned()
            .collect();
        devices.sort_by(|left, right| left.device_id.cmp(&right.device_id));
        Ok(devices)
    }
}

fn validate_registration_authority(
    request: &DirectoryRegistration,
    entries: &HashMap<(String, String), DirectoryEntry>,
    trusted_identity_keys: &HashMap<String, String>,
    allow_tofu: bool,
    now_unix: u64,
) -> AppResult<()> {
    match request.protocol_version {
        2 => {
            if request.device_delegation.is_some() {
                return Err("directory protocol v2 must not carry a device delegation".to_string());
            }
            let root_key = trusted_identity_keys
                .get(&request.identity)
                .cloned()
                .or_else(|| {
                    entries
                        .values()
                        .find(|entry| {
                            entry.identity == request.identity && entry.device_delegation.is_none()
                        })
                        .map(|entry| entry.public_key.clone())
                })
                .or_else(|| allow_tofu.then(|| request.public_key.clone()))
                .ok_or_else(|| {
                    "identity is not provisioned in the Directory trust file".to_string()
                })?;
            if root_key != request.public_key {
                return Err(
                    "protocol v2 registration key must equal the provisioned identity root"
                        .to_string(),
                );
            }
        }
        3 => {
            let root_key = trusted_identity_keys
                .get(&request.identity)
                .ok_or_else(|| {
                    "protocol v3 identity root is not provisioned in the Directory trust file"
                        .to_string()
                })?;
            let delegation = request.device_delegation.as_ref().ok_or_else(|| {
                "directory protocol v3 requires a root-signed device delegation".to_string()
            })?;
            if delegation.identity != request.identity
                || delegation.device_id != request.device_id
                || delegation.device_signing_public_key_base64 != request.public_key
            {
                return Err(
                    "device delegation does not match the registration identity, device, and key"
                        .to_string(),
                );
            }
            verify_device_delegation(
                delegation,
                root_key,
                now_unix,
                &["directory.list-siblings", "directory.register"],
            )?;
        }
        _ => return Err("unsupported Directory registration version".to_string()),
    }
    Ok(())
}

fn validate_device_epoch(
    existing: Option<&DirectoryEntry>,
    request: &DirectoryRegistration,
) -> AppResult<()> {
    let Some(existing) = existing else {
        return Ok(());
    };
    match (
        existing.device_delegation.as_ref(),
        request.device_delegation.as_ref(),
    ) {
        (Some(_), None) => {
            Err("a delegated device cannot downgrade to protocol v2 root authority".to_string())
        }
        (Some(old), Some(new)) if new.key_epoch < old.key_epoch => {
            Err("device delegation key epoch would roll backward".to_string())
        }
        (Some(old), Some(new))
            if new.key_epoch == old.key_epoch
                && (new.delegation_id != old.delegation_id
                    || new.device_signing_public_key_base64
                        != old.device_signing_public_key_base64) =>
        {
            Err("same device key epoch conflicts with existing delegation".to_string())
        }
        (None, Some(new)) if new.key_epoch == 0 => {
            Err("delegated device key epoch must be positive".to_string())
        }
        _ => Ok(()),
    }
}

fn validate_persisted_authority(
    entry: &DirectoryEntry,
    trusted_identity_keys: &HashMap<String, String>,
    allow_tofu: bool,
    persisted_identity_keys: &mut HashMap<String, String>,
) -> AppResult<()> {
    if let Some(delegation) = &entry.device_delegation {
        let root_key = trusted_identity_keys.get(&entry.identity).ok_or_else(|| {
            format!(
                "persisted delegated identity {} is not provisioned in the trust file",
                entry.identity
            )
        })?;
        if delegation.identity != entry.identity
            || delegation.device_id != entry.device_id
            || delegation.device_signing_public_key_base64 != entry.public_key
        {
            return Err(format!(
                "persisted device delegation for {} does not match its endpoint record",
                entry.identity
            ));
        }
        let verification_time = entry
            .last_seen_unix
            .max(delegation.not_before_unix)
            .min(delegation.expires_at_unix.saturating_sub(1));
        verify_device_delegation(
            delegation,
            root_key,
            verification_time,
            &["directory.list-siblings", "directory.register"],
        )?;
        return Ok(());
    }

    let root_key = trusted_identity_keys
        .get(&entry.identity)
        .cloned()
        .or_else(|| persisted_identity_keys.get(&entry.identity).cloned())
        .or_else(|| allow_tofu.then(|| entry.public_key.clone()))
        .ok_or_else(|| {
            format!(
                "persisted Directory identity {} is not provisioned in the trust file",
                entry.identity
            )
        })?;
    if root_key != entry.public_key {
        return Err(format!(
            "persisted Directory key for {} does not match the provisioned key",
            entry.identity
        ));
    }
    persisted_identity_keys.insert(entry.identity.clone(), root_key);
    Ok(())
}

fn load_identity_keys(path: &Path) -> AppResult<HashMap<String, String>> {
    let text = fs::read_to_string(path).map_err(|error| {
        format!(
            "Could not read identity trust file {}: {error}",
            path.display()
        )
    })?;
    let keys: HashMap<String, String> = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid identity trust file {}: {error}", path.display()))?;
    for (identity, public_key) in &keys {
        validate_identity(identity)?;
        validate_public_key(public_key, identity)?;
    }
    Ok(keys)
}

pub(crate) fn validate_public_key(public_key: &str, identity: &str) -> AppResult<()> {
    let decoded = STANDARD
        .decode(public_key)
        .map_err(|error| format!("Invalid public key for {identity}: {error}"))?;
    let bytes: [u8; 32] = decoded
        .try_into()
        .map_err(|_| format!("Public key for {identity} must contain exactly 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes)
        .map_err(|error| format!("Invalid Ed25519 key for {identity}: {error}"))?;
    Ok(())
}

fn verify_device_list_request(
    request: &DeviceListRequest,
    public_key_base64: &str,
) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?;
    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Public key must contain exactly 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 public key: {error}"))?;
    let signature_data = STANDARD
        .decode(&request.signature)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;
    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid Ed25519 signature: {error}"))?;
    let proof = device_list_proof(request)?;
    verifying_key
        .verify_strict(&proof, &signature)
        .map_err(|_| "Device-list signature verification failed".to_string())
}

fn entry_is_live(entry: &DirectoryEntry, now: u64) -> bool {
    entry.last_seen_unix <= now.saturating_add(REGISTRATION_FRESHNESS_SECONDS)
        && now.saturating_sub(entry.last_seen_unix) <= ENTRY_LIVE_SECONDS
        && entry.device_delegation.as_ref().is_none_or(|delegation| {
            now >= delegation.not_before_unix && now < delegation.expires_at_unix
        })
}

pub(crate) fn validate_identity(value: &str) -> AppResult<()> {
    if value.is_empty() || value.len() > MAX_IDENTITY_BYTES || !value.is_ascii() {
        return Err(format!(
            "identity must be a non-empty ASCII DNS name of at most {MAX_IDENTITY_BYTES} bytes"
        ));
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

pub(crate) fn validate_device_id(value: &str) -> AppResult<()> {
    if value.is_empty()
        || value.len() > MAX_DEVICE_ID_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
    {
        return Err(format!(
            "device_id must use 1-{MAX_DEVICE_ID_BYTES} safe ASCII characters"
        ));
    }
    Ok(())
}

fn validate_address(value: &str) -> AppResult<()> {
    if value.len() > MAX_ADDRESS_BYTES {
        return Err(format!("address must be at most {MAX_ADDRESS_BYTES} bytes"));
    }
    let uri: axum::http::Uri = value
        .parse()
        .map_err(|_| "address must be a valid absolute HTTPS URL".to_string())?;
    if uri.scheme_str() != Some("https") || uri.authority().is_none() {
        return Err("address must be a valid absolute HTTPS URL".to_string());
    }
    if !matches!(uri.path(), "" | "/") || uri.query().is_some() {
        return Err("address must not contain a path, query, or fragment".to_string());
    }
    Ok(())
}

fn validate_tls_fingerprint(value: &str) -> AppResult<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(
            "TLS certificate fingerprint must be 64 lowercase hexadecimal characters".to_string(),
        );
    }
    Ok(())
}

fn verify_registration(request: &DirectoryRegistration, public_key_base64: &str) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Public key must contain exactly 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 public key: {error}"))?;

    let signature_data = STANDARD
        .decode(&request.signature)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid Ed25519 signature: {error}"))?;

    let proof =
        match request.protocol_version {
            1 => serde_json::to_vec(&RegistrationProofV1 {
                protocol_version: request.protocol_version,
                identity: &request.identity,
                device_id: &request.device_id,
                address: &request.address,
                public_key: &request.public_key,
                registered_at_unix: request.registered_at_unix,
            }),
            2 => serde_json::to_vec(&RegistrationProofV2 {
                protocol_version: request.protocol_version,
                identity: &request.identity,
                device_id: &request.device_id,
                address: &request.address,
                public_key: &request.public_key,
                tls_certificate_sha256: request.tls_certificate_sha256.as_deref().ok_or_else(
                    || "directory protocol v2 requires a TLS fingerprint".to_string(),
                )?,
                registered_at_unix: request.registered_at_unix,
            }),
            3 => serde_json::to_vec(&RegistrationProofV3 {
                protocol_version: request.protocol_version,
                identity: &request.identity,
                device_id: &request.device_id,
                address: &request.address,
                public_key: &request.public_key,
                tls_certificate_sha256: request.tls_certificate_sha256.as_deref().ok_or_else(
                    || "directory protocol v3 requires a TLS fingerprint".to_string(),
                )?,
                device_delegation: request.device_delegation.as_ref().ok_or_else(|| {
                    "directory protocol v3 requires a root-signed device delegation".to_string()
                })?,
                registered_at_unix: request.registered_at_unix,
            }),
            _ => return Err("Unsupported directory protocol version".to_string()),
        }
        .map_err(|error| format!("Could not serialize registration proof: {error}"))?;

    verifying_key
        .verify_strict(&proof, &signature)
        .map_err(|_| "Registration signature verification failed".to_string())
}

fn load_entries(path: &Path) -> AppResult<Vec<DirectoryEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let file: DirectoryFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid directory file {}: {error}", path.display()))?;

    Ok(file.entries)
}

fn save_entries(path: &Path, entries: &[DirectoryEntry]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid directory path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&DirectoryFile {
        entries: entries.to_vec(),
    })
    .map_err(|error| format!("Could not serialize directory: {error}"))?;

    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("Invalid directory filename: {}", path.display()))?;
    let temporary = parent.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        now_unix()?
    ));
    let result = (|| -> AppResult<()> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not create {}: {error}", temporary.display()))?;

        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
        file.sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", temporary.display()))?;
        fs::rename(&temporary, path).map_err(|error| {
            format!(
                "Could not atomically replace {} with {}: {error}",
                path.display(),
                temporary.display()
            )
        })?;

        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;
        OpenOptions::new()
            .read(true)
            .open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| format!("Could not sync {}: {error}", parent.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use getrandom::{SysRng, rand_core::UnwrapErr};
    use tempfile::tempdir;

    fn signed_registration(
        signing_key: &SigningKey,
        identity: &str,
        device_id: &str,
        address: &str,
        registered_at_unix: u64,
    ) -> DirectoryRegistration {
        signed_tls_registration(
            signing_key,
            identity,
            device_id,
            address,
            &"ab".repeat(32),
            registered_at_unix,
        )
    }

    fn signed_tls_registration(
        signing_key: &SigningKey,
        identity: &str,
        device_id: &str,
        address: &str,
        fingerprint: &str,
        registered_at_unix: u64,
    ) -> DirectoryRegistration {
        let public_key = STANDARD.encode(signing_key.verifying_key().to_bytes());
        let mut request = DirectoryRegistration {
            protocol_version: 2,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            address: address.to_string(),
            public_key,
            tls_certificate_sha256: Some(fingerprint.to_string()),
            device_delegation: None,
            registered_at_unix,
            signature: String::new(),
        };
        let proof = serde_json::to_vec(&RegistrationProofV2 {
            protocol_version: request.protocol_version,
            identity: &request.identity,
            device_id: &request.device_id,
            address: &request.address,
            public_key: &request.public_key,
            tls_certificate_sha256: request.tls_certificate_sha256.as_deref().unwrap(),
            registered_at_unix: request.registered_at_unix,
        })
        .expect("serialize TLS proof");
        request.signature = STANDARD.encode(signing_key.sign(&proof).to_bytes());
        request
    }

    fn signed_delegated_registration(
        root_key: &SigningKey,
        device_key: &SigningKey,
        identity: &str,
        device_id: &str,
        address: &str,
        key_epoch: u64,
        now: u64,
    ) -> DirectoryRegistration {
        let public_key = STANDARD.encode(device_key.verifying_key().to_bytes());
        let mut delegation = DeviceDelegationV1 {
            protocol_version: 1,
            delegation_id: uuid::Uuid::new_v4().to_string(),
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            device_signing_public_key_base64: public_key.clone(),
            key_epoch,
            purposes: vec![
                "directory.list-siblings".to_string(),
                "directory.register".to_string(),
                "federation.sign".to_string(),
                "kin.sign".to_string(),
            ],
            not_before_unix: now.saturating_sub(1),
            expires_at_unix: now + 30 * 24 * 60 * 60,
            issued_at_unix: now.saturating_sub(1),
            root_signature_base64: String::new(),
        };
        delegation.root_signature_base64 = STANDARD.encode(
            root_key
                .sign(&crate::delegation::delegation_proof(&delegation).expect("delegation proof"))
                .to_bytes(),
        );
        let mut request = DirectoryRegistration {
            protocol_version: 3,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            address: address.to_string(),
            public_key,
            tls_certificate_sha256: Some("ab".repeat(32)),
            device_delegation: Some(delegation),
            registered_at_unix: now,
            signature: String::new(),
        };
        let proof = serde_json::to_vec(&RegistrationProofV3 {
            protocol_version: request.protocol_version,
            identity: &request.identity,
            device_id: &request.device_id,
            address: &request.address,
            public_key: &request.public_key,
            tls_certificate_sha256: request.tls_certificate_sha256.as_deref().unwrap(),
            device_delegation: request.device_delegation.as_ref().unwrap(),
            registered_at_unix: request.registered_at_unix,
        })
        .expect("serialize delegated registration proof");
        request.signature = STANDARD.encode(device_key.sign(&proof).to_bytes());
        request
    }

    fn generate_key() -> SigningKey {
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    fn signed_device_list(
        signing_key: &SigningKey,
        identity: &str,
        requesting_device_id: &str,
        requested_at_unix: u64,
    ) -> DeviceListRequest {
        let proof = serde_json::to_vec(&DeviceListProofV1 {
            protocol_version: 1,
            identity,
            requesting_device_id,
            requested_at_unix,
        })
        .expect("serialize device-list proof");
        DeviceListRequest {
            protocol_version: 1,
            identity: identity.to_string(),
            requesting_device_id: requesting_device_id.to_string(),
            requested_at_unix,
            signature: STANDARD.encode(signing_key.sign(&proof).to_bytes()),
        }
    }

    #[test]
    fn device_list_proof_matches_core_v1_interop_vector() {
        let request = DeviceListRequest {
            protocol_version: 1,
            identity: "maxwell.macksie.com".to_string(),
            requesting_device_id: "phone-main".to_string(),
            requested_at_unix: 1_785_583_200,
            signature: String::new(),
        };
        assert_eq!(
            device_list_proof(&request).expect("device-list proof"),
            br#"{"protocol_version":1,"identity":"maxwell.macksie.com","requesting_device_id":"phone-main","requested_at_unix":1785583200}"#,
        );
    }

    #[test]
    fn registers_and_looks_up_identity() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            now,
        );

        let entry = store.register(request).expect("register identity");

        assert_eq!(entry.address, "https://1.2.3.4:7331");

        let looked_up = store
            .lookup("maxwell.macksie.com")
            .expect("lookup")
            .expect("entry present");

        assert_eq!(looked_up, entry);
    }

    #[test]
    fn v2_registration_binds_https_address_and_certificate_fingerprint() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let fingerprint = "ab".repeat(32);
        let request = signed_tls_registration(
            &key,
            "maxwell.macksie.com",
            "megadesk",
            "https://192.0.2.10:7332",
            &fingerprint,
            now_unix().expect("now"),
        );

        let entry = store.register(request).expect("register pinned transport");
        assert_eq!(
            entry.tls_certificate_sha256.as_deref(),
            Some(fingerprint.as_str())
        );
    }

    #[test]
    fn v3_allows_two_distinct_root_delegated_device_keys() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("directory.json");
        let root = generate_key();
        let mut trust = HashMap::new();
        trust.insert(
            "maxwell.macksie.com".to_string(),
            STANDARD.encode(root.verifying_key().to_bytes()),
        );
        let store = Directory::load_from_path_with_trust(path.clone(), trust.clone(), false)
            .expect("strict directory");
        let phone = generate_key();
        let desktop = generate_key();
        let now = now_unix().expect("now");
        store
            .register(signed_delegated_registration(
                &root,
                &phone,
                "maxwell.macksie.com",
                "phone",
                "https://192.0.2.10:7332",
                1,
                now,
            ))
            .expect("register phone delegation");
        store
            .register(signed_delegated_registration(
                &root,
                &desktop,
                "maxwell.macksie.com",
                "desktop",
                "https://192.0.2.11:7332",
                1,
                now,
            ))
            .expect("register desktop delegation");

        let devices = store
            .list_devices(&signed_device_list(
                &phone,
                "maxwell.macksie.com",
                "phone",
                now,
            ))
            .expect("delegated sibling listing");
        assert_eq!(devices.len(), 2);
        assert_ne!(devices[0].public_key, devices[1].public_key);

        Directory::load_from_path_with_trust(path, trust, false)
            .expect("persisted delegated entries reverify at startup");
    }

    #[test]
    fn v3_rejects_foreign_root_and_registration_delegation_mismatch() {
        let directory = tempdir().expect("temporary directory");
        let root = generate_key();
        let foreign_root = generate_key();
        let device = generate_key();
        let mut trust = HashMap::new();
        trust.insert(
            "maxwell.macksie.com".to_string(),
            STANDARD.encode(root.verifying_key().to_bytes()),
        );
        let store = Directory::load_from_path_with_trust(
            directory.path().join("directory.json"),
            trust,
            false,
        )
        .expect("strict directory");
        let now = now_unix().expect("now");

        let foreign = signed_delegated_registration(
            &foreign_root,
            &device,
            "maxwell.macksie.com",
            "phone",
            "https://192.0.2.10:7332",
            1,
            now,
        );
        assert!(
            store
                .register(foreign)
                .unwrap_err()
                .contains("root signature")
        );

        let mut mismatch = signed_delegated_registration(
            &root,
            &device,
            "maxwell.macksie.com",
            "phone",
            "https://192.0.2.10:7332",
            1,
            now,
        );
        mismatch.device_delegation.as_mut().unwrap().device_id = "other".to_string();
        assert!(
            store
                .register(mismatch)
                .unwrap_err()
                .contains("does not match")
        );
    }

    #[test]
    fn v2_rejects_plaintext_invalid_and_tampered_transport_bindings() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let now = now_unix().expect("now");

        let plaintext = signed_tls_registration(
            &key,
            "maxwell.macksie.com",
            "megadesk",
            "http://192.0.2.10:7332",
            &"ab".repeat(32),
            now,
        );
        assert!(store.register(plaintext).unwrap_err().contains("https://"));

        let invalid = signed_tls_registration(
            &key,
            "maxwell.macksie.com",
            "megadesk",
            "https://192.0.2.10:7332",
            "NOT-A-FINGERPRINT",
            now,
        );
        assert!(
            store
                .register(invalid)
                .unwrap_err()
                .contains("lowercase hexadecimal")
        );

        let mut tampered = signed_tls_registration(
            &key,
            "maxwell.macksie.com",
            "megadesk",
            "https://192.0.2.10:7332",
            &"ab".repeat(32),
            now,
        );
        tampered.tls_certificate_sha256 = Some("cd".repeat(32));
        assert!(
            store
                .register(tampered)
                .unwrap_err()
                .contains("signature verification")
        );
    }

    #[test]
    fn same_device_key_can_rotate_its_signed_certificate_fingerprint() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let now = now_unix().expect("now");

        store
            .register(signed_tls_registration(
                &key,
                "maxwell.macksie.com",
                "megadesk",
                "https://192.0.2.10:7332",
                &"ab".repeat(32),
                now,
            ))
            .expect("register first certificate");
        let rotated_fingerprint = "cd".repeat(32);
        let rotated = store
            .register(signed_tls_registration(
                &key,
                "maxwell.macksie.com",
                "megadesk",
                "https://192.0.2.10:7332",
                &rotated_fingerprint,
                now + 1,
            ))
            .expect("rotate signed certificate");

        assert_eq!(
            rotated.tls_certificate_sha256.as_deref(),
            Some(rotated_fingerprint.as_str())
        );
        assert_eq!(
            store
                .lookup("maxwell.macksie.com")
                .expect("lookup")
                .expect("entry")
                .tls_certificate_sha256,
            rotated.tls_certificate_sha256
        );
    }

    #[test]
    fn one_identity_can_register_multiple_devices() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let now = now_unix().expect("now");

        let phone_key = generate_key();
        let phone = signed_registration(
            &phone_key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            now,
        );
        store.register(phone).expect("register phone");

        let desktop = signed_registration(
            &phone_key,
            "maxwell.macksie.com",
            "desktop",
            "https://5.6.7.8:7331",
            now,
        );
        store.register(desktop).expect("register desktop");

        let devices = store
            .list_devices(&signed_device_list(
                &phone_key,
                "maxwell.macksie.com",
                "phone",
                now,
            ))
            .expect("list devices");

        assert_eq!(devices.len(), 2);
        assert!(devices.iter().any(|entry| entry.device_id == "phone"));
        assert!(devices.iter().any(|entry| entry.device_id == "desktop"));

        let attacker = generate_key();
        let error = store
            .list_devices(&signed_device_list(
                &attacker,
                "maxwell.macksie.com",
                "phone",
                now,
            ))
            .expect_err("foreign key must not enumerate sibling devices");
        assert!(error.contains("signature verification"));
    }

    #[test]
    fn unknown_identity_returns_none() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        assert!(
            store
                .lookup("nobody.macksie.com")
                .expect("lookup")
                .is_none()
        );
        assert!(store.lookup("../maxwell").is_err());
        let key = generate_key();
        assert!(
            store
                .list_devices(&signed_device_list(
                    &key,
                    "Maxwell.macksie.com",
                    "phone",
                    now_unix().unwrap(),
                ))
                .is_err()
        );
    }

    #[test]
    fn rejects_tampered_registration() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let mut request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            now,
        );
        request.address = "https://evil.example:1".to_string();

        let error = store
            .register(request)
            .expect_err("tampered request must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn rejects_key_change_for_existing_device() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let first = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            now,
        );
        store.register(first).expect("first registration");

        let other_key = generate_key();
        let second = signed_registration(
            &other_key,
            "maxwell.macksie.com",
            "phone",
            "https://5.6.7.8:7331",
            now,
        );

        let error = store
            .register(second)
            .expect_err("key change must be rejected");

        assert!(error.contains("must equal the provisioned identity root"));
    }

    #[test]
    fn rejects_undelegated_key_on_a_new_device_id() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let now = now_unix().expect("now");
        let identity_key = generate_key();
        store
            .register(signed_registration(
                &identity_key,
                "maxwell.macksie.com",
                "phone",
                "https://1.2.3.4:7331",
                now,
            ))
            .expect("register identity key");

        let attacker_key = generate_key();
        let error = store
            .register(signed_registration(
                &attacker_key,
                "maxwell.macksie.com",
                "invented-device",
                "https://5.6.7.8:7331",
                now,
            ))
            .expect_err("new device must not establish a second identity key");
        assert!(error.contains("must equal the provisioned identity root"));
    }

    #[test]
    fn rejects_legacy_unpinned_registration() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let now = now_unix().expect("now");
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        let proof = serde_json::to_vec(&RegistrationProofV1 {
            protocol_version: 1,
            identity: "maxwell.macksie.com",
            device_id: "phone",
            address: "http://1.2.3.4:7331",
            public_key: &public_key,
            registered_at_unix: now,
        })
        .expect("serialize legacy proof");
        let request = DirectoryRegistration {
            protocol_version: 1,
            identity: "maxwell.macksie.com".to_string(),
            device_id: "phone".to_string(),
            address: "http://1.2.3.4:7331".to_string(),
            public_key,
            tls_certificate_sha256: None,
            device_delegation: None,
            registered_at_unix: now,
            signature: STANDARD.encode(key.sign(&proof).to_bytes()),
        };

        assert!(store.register(request).unwrap_err().contains("protocol v2"));
    }

    #[test]
    fn rejects_signed_registration_state_rollback() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let now = now_unix().expect("now");
        store
            .register(signed_registration(
                &key,
                "maxwell.macksie.com",
                "phone",
                "https://new.example:7332",
                now,
            ))
            .expect("register newest state");

        let error = store
            .register(signed_registration(
                &key,
                "maxwell.macksie.com",
                "phone",
                "https://old.example:7332",
                now - 1,
            ))
            .expect_err("older signed state must not replace newer state");
        assert!(error.contains("roll device state backward"));
    }

    #[test]
    fn stale_endpoints_are_not_returned_as_online() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");
        let key = generate_key();
        let now = now_unix().expect("now");
        store
            .register(signed_registration(
                &key,
                "maxwell.macksie.com",
                "phone",
                "https://1.2.3.4:7331",
                now,
            ))
            .expect("register endpoint");
        store
            .entries
            .lock()
            .expect("entries")
            .get_mut(&("maxwell.macksie.com".to_string(), "phone".to_string()))
            .expect("entry")
            .last_seen_unix = now - ENTRY_LIVE_SECONDS - 1;

        assert!(store.lookup("maxwell.macksie.com").unwrap().is_none());
        assert!(
            store
                .list_devices(&signed_device_list(
                    &key,
                    "maxwell.macksie.com",
                    "phone",
                    now,
                ))
                .unwrap_err()
                .contains("not currently registered")
        );

        store
            .entries
            .lock()
            .expect("entries")
            .get_mut(&("maxwell.macksie.com".to_string(), "phone".to_string()))
            .expect("entry")
            .last_seen_unix = now + REGISTRATION_FRESHNESS_SECONDS + 1;
        assert!(
            store.lookup("maxwell.macksie.com").unwrap().is_none(),
            "a far-future timestamp must not remain live indefinitely"
        );
    }

    #[test]
    fn canonical_names_and_base_https_addresses_are_required() {
        for identity in [
            "Maxwell.macksie.com",
            "maxwell",
            "bad..example",
            "-bad.example",
        ] {
            assert!(validate_identity(identity).is_err(), "accepted {identity}");
        }
        assert!(validate_identity("maxwell.macksie.com").is_ok());
        for device in ["", "../phone", "phone/device", "phone device"] {
            assert!(validate_device_id(device).is_err(), "accepted {device}");
        }
        assert!(validate_device_id("phone-1").is_ok());
        for address in [
            "http://example.com:7332",
            "https://example.com:7332/path",
            "https://example.com:7332/?query=yes",
            "not-a-url",
        ] {
            assert!(validate_address(address).is_err(), "accepted {address}");
        }
        assert!(validate_address("https://example.com:7332").is_ok());
    }

    #[test]
    fn strict_directory_requires_a_preprovisioned_identity_public_key() {
        let directory = tempdir().expect("temporary directory");
        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        let mut trust = HashMap::new();
        trust.insert("maxwell.macksie.com".to_string(), public_key);
        let store = Directory::load_from_path_with_trust(
            directory.path().join("directory.json"),
            trust,
            false,
        )
        .expect("strict directory");
        let now = now_unix().expect("now");

        store
            .register(signed_registration(
                &key,
                "maxwell.macksie.com",
                "megadesk",
                "https://192.0.2.10:7332",
                now,
            ))
            .expect("provisioned identity registers");

        let unknown = generate_key();
        assert!(
            store
                .register(signed_registration(
                    &unknown,
                    "scarlett.macksie.com",
                    "phone",
                    "https://192.0.2.11:7332",
                    now,
                ))
                .unwrap_err()
                .contains("not provisioned")
        );
    }

    #[test]
    fn strict_startup_rejects_persisted_state_outside_the_trust_file() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("directory.json");
        let attacker = generate_key();
        Directory::load_from_path(path.clone())
            .expect("lab directory")
            .register(signed_registration(
                &attacker,
                "maxwell.macksie.com",
                "unknown-device",
                "https://192.0.2.99:7332",
                now_unix().expect("now"),
            ))
            .expect("write hostile persisted state");

        let legitimate = generate_key();
        let mut trust = HashMap::new();
        trust.insert(
            "maxwell.macksie.com".to_string(),
            STANDARD.encode(legitimate.verifying_key().to_bytes()),
        );
        let error = Directory::load_from_path_with_trust(path, trust, false)
            .err()
            .expect("strict startup must reject the foreign persisted key");
        assert!(error.contains("does not match the provisioned key"));
    }

    #[test]
    fn rejects_stale_registration_timestamp() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            1,
        );

        let error = store
            .register(request)
            .expect_err("stale timestamp must be rejected");

        assert!(error.contains("too far from the server clock"));
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("directory.json");

        let key = generate_key();
        let now = now_unix().expect("now");
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "https://1.2.3.4:7331",
            now,
        );

        Directory::load_from_path(path.clone())
            .expect("load directory")
            .register(request)
            .expect("register identity");

        let reloaded = Directory::load_from_path(path)
            .expect("reload directory")
            .lookup("maxwell.macksie.com")
            .expect("lookup")
            .expect("entry present");

        assert_eq!(reloaded.address, "https://1.2.3.4:7331");
        assert_eq!(
            fs::metadata(directory.path().join("directory.json"))
                .expect("directory metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
