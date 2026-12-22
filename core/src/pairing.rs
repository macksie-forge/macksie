use crate::{error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use getrandom::fill;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const PAIRING_TTL_SECONDS: u64 = 300;
const MAX_FAILED_ATTEMPTS: u8 = 10;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PairingStart {
    pub code: String,
    pub expires_at_unix: u64,
    pub one_time: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PairingChallenge {
    pub protocol_version: u8,
    pub challenge: String,
    pub expires_at_unix: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PairingApproval {
    pub code: String,
    pub identity: String,
    pub device_id: String,
    pub device_name: String,
    pub device_type: String,
    pub public_key: String,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TrustedDevice {
    pub identity: String,
    pub device_id: String,
    pub device_name: String,
    pub device_type: String,
    pub public_key: String,
    pub paired_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct TrustedDeviceFile {
    devices: Vec<TrustedDevice>,
}

#[derive(Clone)]
struct ActivePairing {
    code: String,
    challenge: String,
    expires_at_unix: u64,
    failed_attempts: u8,
}

struct PairingState {
    active: Option<ActivePairing>,
    trusted: Vec<TrustedDevice>,
    used_codes: Vec<String>,
}

pub struct PairingManager {
    owner_identity: String,
    trusted_path: PathBuf,
    state: Mutex<PairingState>,
}

#[derive(Serialize)]
struct PairingProof<'a> {
    protocol_version: u8,
    challenge: &'a str,
    identity: &'a str,
    device_id: &'a str,
    device_name: &'a str,
    device_type: &'a str,
    public_key: &'a str,
}

pub fn load_pairing_manager(
    base_dir: Option<&Path>,
    owner_identity: &str,
) -> AppResult<PairingManager> {
    let path = state_dir(base_dir)?.join("trusted_devices.json");

    PairingManager::load_from_path(path, owner_identity)
}

impl PairingManager {
    pub fn load_from_path(trusted_path: PathBuf, owner_identity: &str) -> AppResult<Self> {
        let trusted = load_trusted_devices(&trusted_path)?;

        Ok(Self {
            owner_identity: owner_identity.to_string(),
            trusted_path,
            state: Mutex::new(PairingState {
                active: None,
                trusted,
                used_codes: Vec::new(),
            }),
        })
    }

    pub fn start(&self) -> AppResult<PairingStart> {
        let now = now_unix()?;
        let expires_at_unix = now + PAIRING_TTL_SECONDS;
        let mut random = [0_u8; 36];

        fill(&mut random).map_err(|error| format!("Could not generate pairing data: {error}"))?;

        let mut number_bytes = [0_u8; 4];
        number_bytes.copy_from_slice(&random[..4]);

        let code = format!("{:06}", u32::from_le_bytes(number_bytes) % 1_000_000);

        let challenge = STANDARD.encode(&random[4..]);

        let mut state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;

        if state.used_codes.contains(&code) {
            return Err("Generated pairing code collides with a used code; retry".to_string());
        }

        state.active = Some(ActivePairing {
            code: code.clone(),
            challenge,
            expires_at_unix,
            failed_attempts: 0,
        });

        Ok(PairingStart {
            code,
            expires_at_unix,
            one_time: true,
        })
    }

    pub fn has_active_session(&self) -> AppResult<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;
        Ok(state.active.is_some())
    }

    pub fn challenge(&self, code: &str) -> AppResult<PairingChallenge> {
        let now = now_unix()?;

        let mut state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;

        let session = state
            .active
            .clone()
            .ok_or_else(|| "No pairing session is active".to_string())?;

        if session.expires_at_unix <= now {
            state.used_codes.push(session.code.clone());
            state.active = None;
            return Err("Pairing session expired".to_string());
        }

        if session.code != code {
            if record_failed_attempt(&mut state) {
                state.used_codes.push(session.code.clone());
                state.active = None;
                return Err("Too many invalid pairing attempts".to_string());
            }

            return Err("Invalid pairing code".to_string());
        }

        Ok(PairingChallenge {
            protocol_version: 1,
            challenge: session.challenge,
            expires_at_unix: session.expires_at_unix,
        })
    }

    pub fn approve(&self, request: PairingApproval) -> AppResult<TrustedDevice> {
        let now = now_unix()?;

        let mut state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;

        let session = state
            .active
            .clone()
            .ok_or_else(|| "No pairing session is active".to_string())?;

        if session.expires_at_unix <= now {
            state.used_codes.push(session.code.clone());
            state.active = None;
            return Err("Pairing session expired".to_string());
        }

        if request.code != session.code {
            if record_failed_attempt(&mut state) {
                state.used_codes.push(session.code.clone());
                state.active = None;
                return Err("Too many invalid pairing attempts".to_string());
            }

            return Err("Invalid pairing code".to_string());
        }

        if request.identity != self.owner_identity {
            return Err(format!("Device identity must be {}", self.owner_identity));
        }

        let device_id = Uuid::parse_str(&request.device_id)
            .map_err(|error| format!("Invalid device ID: {error}"))?;

        let public_key_data = STANDARD
            .decode(&request.public_key)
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

        let proof = approval_message(&session.challenge, &request)?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Pairing signature verification failed".to_string())?;

        let trusted_device = TrustedDevice {
            identity: request.identity,
            device_id: device_id.to_string(),
            device_name: request.device_name,
            device_type: request.device_type,
            public_key: request.public_key,
            paired_at_unix: now,
        };

        let mut trusted = state.trusted.clone();

        if let Some(existing) = trusted
            .iter_mut()
            .find(|device| device.device_id == trusted_device.device_id)
        {
            *existing = trusted_device.clone();
        } else {
            trusted.push(trusted_device.clone());
        }

        save_trusted_devices(&self.trusted_path, &trusted)?;

        state.used_codes.push(session.code.clone());
        state.trusted = trusted;
        state.active = None;

        Ok(trusted_device)
    }

    pub fn trusted_devices(&self) -> AppResult<Vec<TrustedDevice>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;

        Ok(state.trusted.clone())
    }

    /// Merges a trusted-device list pulled from a sibling device of the
    /// same identity. Keyed by `device_id`, keeping whichever side's entry
    /// has the later `paired_at_unix` (last-write-wins) — simple, not a
    /// full CRDT, but correct for the append/re-pair cases this needs to
    /// handle today. Returns how many entries were added or updated.
    pub fn merge_trusted_devices(&self, incoming: Vec<TrustedDevice>) -> AppResult<usize> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Pairing state lock failed".to_string())?;

        let mut changed = 0;

        for candidate in incoming {
            match state
                .trusted
                .iter_mut()
                .find(|existing| existing.device_id == candidate.device_id)
            {
                Some(existing) if candidate.paired_at_unix > existing.paired_at_unix => {
                    *existing = candidate;
                    changed += 1;
                }
                Some(_) => {}
                None => {
                    state.trusted.push(candidate);
                    changed += 1;
                }
            }
        }

        if changed > 0 {
            let snapshot = state.trusted.clone();
            save_trusted_devices(&self.trusted_path, &snapshot)?;
        }

        Ok(changed)
    }
}

fn record_failed_attempt(state: &mut PairingState) -> bool {
    let Some(session) = state.active.as_mut() else {
        return false;
    };

    session.failed_attempts = session.failed_attempts.saturating_add(1);
    session.failed_attempts >= MAX_FAILED_ATTEMPTS
}

fn approval_message(challenge: &str, request: &PairingApproval) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&PairingProof {
        protocol_version: 1,
        challenge,
        identity: &request.identity,
        device_id: &request.device_id,
        device_name: &request.device_name,
        device_type: &request.device_type,
        public_key: &request.public_key,
    })
    .map_err(|error| format!("Could not serialize pairing proof: {error}"))
}

fn load_trusted_devices(path: &Path) -> AppResult<Vec<TrustedDevice>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let file: TrustedDeviceFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid trusted-device file {}: {error}", path.display()))?;

    Ok(file.devices)
}

fn save_trusted_devices(path: &Path, devices: &[TrustedDevice]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid trusted-device path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&TrustedDeviceFile {
        devices: devices.to_vec(),
    })
    .map_err(|error| format!("Could not serialize trusted devices: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(&crate::state_seal::seal_for(
        path,
        format!("{text}\n").as_bytes(),
    )?)
    .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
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

    fn test_manager(path: PathBuf) -> PairingManager {
        PairingManager::load_from_path(path, "maxwell.macksie.com").expect("load pairing manager")
    }

    fn signed_request(manager: &PairingManager) -> PairingApproval {
        let start = manager.start().expect("start pairing");

        let challenge = manager.challenge(&start.code).expect("get challenge");

        let mut random = UnwrapErr(SysRng);
        let signing_key = SigningKey::generate(&mut random);

        let mut request = PairingApproval {
            code: start.code,
            identity: "maxwell.macksie.com".to_string(),
            device_id: Uuid::new_v4().to_string(),
            device_name: "macksie-phone".to_string(),
            device_type: "android".to_string(),
            public_key: STANDARD.encode(signing_key.verifying_key().to_bytes()),
            signature: String::new(),
        };

        let proof =
            approval_message(&challenge.challenge, &request).expect("serialize pairing proof");

        let signature: Signature = signing_key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        request
    }

    #[test]
    fn creates_temporary_pairing_session() {
        let directory = tempdir().expect("temporary directory");
        let manager = test_manager(directory.path().join("trusted.json"));

        let start = manager.start().expect("start pairing");
        let challenge = manager.challenge(&start.code).expect("get challenge");

        assert_eq!(start.code.len(), 6);
        assert!(start.code.chars().all(|value| value.is_ascii_digit()));
        assert!(start.one_time);
        assert_eq!(challenge.protocol_version, 1);
        assert!(!challenge.challenge.is_empty());
    }

    #[test]
    fn verifies_and_persists_trusted_device() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("trusted.json");
        let manager = test_manager(path.clone());

        let request = signed_request(&manager);
        let trusted = manager.approve(request).expect("approve device");

        let reloaded = test_manager(path)
            .trusted_devices()
            .expect("reload trusted devices");

        assert_eq!(trusted.device_name, "macksie-phone");
        assert_eq!(reloaded, vec![trusted]);
    }

    #[test]
    fn locks_pairing_after_repeated_wrong_codes() {
        let directory = tempdir().expect("temporary directory");
        let manager = test_manager(directory.path().join("trusted.json"));

        let start = manager.start().expect("start pairing");

        let wrong_code = if start.code == "000000" {
            "999999"
        } else {
            "000000"
        };

        for _ in 0..9 {
            let error = manager
                .challenge(wrong_code)
                .expect_err("wrong code must fail");

            assert!(error.contains("Invalid pairing code"));
        }

        let error = manager
            .challenge(wrong_code)
            .expect_err("tenth attempt must lock pairing");

        assert!(error.contains("Too many invalid pairing attempts"));

        let error = manager
            .challenge(&start.code)
            .expect_err("locked session must be gone");

        assert!(error.contains("No pairing session is active"));
    }

    #[test]
    fn rejects_tampered_pairing_proof() {
        let directory = tempdir().expect("temporary directory");
        let manager = test_manager(directory.path().join("trusted.json"));

        let mut request = signed_request(&manager);
        request.device_name = "tampered-device".to_string();

        let error = manager
            .approve(request)
            .expect_err("tampered proof must fail");

        assert!(error.contains("signature verification failed"));
        assert!(
            manager
                .trusted_devices()
                .expect("trusted devices")
                .is_empty()
        );
    }

    #[test]
    fn merge_adds_unknown_devices_and_prefers_newer_pairing() {
        let directory = tempdir().expect("temporary directory");
        let manager = test_manager(directory.path().join("trusted.json"));

        let request = signed_request(&manager);
        let original = manager.approve(request).expect("approve device");

        let mut stale_update = original.clone();
        stale_update.device_name = "should-not-win".to_string();
        stale_update.paired_at_unix = original.paired_at_unix.saturating_sub(1);

        let mut fresh_update = original.clone();
        fresh_update.device_name = "renamed-elsewhere".to_string();
        fresh_update.paired_at_unix = original.paired_at_unix + 1000;

        let brand_new = TrustedDevice {
            identity: "maxwell.macksie.com".to_string(),
            device_id: Uuid::new_v4().to_string(),
            device_name: "another-device".to_string(),
            device_type: "linux-desktop".to_string(),
            public_key: original.public_key.clone(),
            paired_at_unix: original.paired_at_unix,
        };

        let changed = manager
            .merge_trusted_devices(vec![stale_update, fresh_update, brand_new.clone()])
            .expect("merge trusted devices");

        assert_eq!(changed, 2);

        let devices = manager.trusted_devices().expect("trusted devices");
        assert_eq!(devices.len(), 2);

        let merged_original = devices
            .iter()
            .find(|device| device.device_id == original.device_id)
            .expect("original device present");

        assert_eq!(merged_original.device_name, "renamed-elsewhere");
        assert!(
            devices
                .iter()
                .any(|device| device.device_id == brand_new.device_id)
        );
    }
}
