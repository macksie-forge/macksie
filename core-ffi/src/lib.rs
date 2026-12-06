//! Thin FFI surface exposing the portable `macksie-core` library to Android
//! (via uniffi + cargo-ndk) and any other non-Rust host. Deliberately
//! minimal: lifecycle plus access to the embedded loopback bearer token.
//! Everything else (pairing, sending, connecting, syncing) keeps happening
//! over the same HTTP API. The token bridge is process-local and exists so
//! Android can honor Core's local authentication without hard-coding or
//! exporting the secret to a configured remote node.
//!
//! Only synchronous calls cross the FFI boundary: a single persistent Tokio
//! runtime is created here and kept alive for the process's lifetime, with
//! `macksie_core::start`/`CoreHandle::stop` run on it via `block_on`.

use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreFfiError {
    #[error("{reason}")]
    Failed { reason: String },
}

impl From<String> for CoreFfiError {
    fn from(reason: String) -> Self {
        Self::Failed { reason }
    }
}

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static HANDLE: Mutex<Option<macksie_core::CoreHandle>> = Mutex::new(None);
static BASE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| Runtime::new().expect("create Macksie Core Tokio runtime"))
}

/// Starts Core embedded in this process, using `base_dir` (an app-private
/// data directory, e.g. Android's `Context.filesDir`) for all state.
/// Idempotent — calling it again while already running is a no-op.
#[uniffi::export]
pub fn start_core(base_dir: String, device_type: String) -> Result<(), CoreFfiError> {
    let mut guard = HANDLE.lock().expect("Core handle lock poisoned");

    if guard.is_some() {
        return Ok(());
    }

    let base_dir = PathBuf::from(base_dir);
    let handle = runtime().block_on(macksie_core::start(Some(base_dir.clone()), &device_type))?;

    *guard = Some(handle);
    *BASE_DIR.lock().expect("Core base-dir lock poisoned") = Some(base_dir);

    Ok(())
}

/// Starts Core using a wrapping secret supplied by the platform's protected
/// credential store. The secret is consumed by Rust and is never persisted by
/// the FFI layer.
#[uniffi::export]
pub fn start_core_with_key_secret(
    base_dir: String,
    device_type: String,
    key_secret: String,
) -> Result<(), CoreFfiError> {
    let mut guard = HANDLE.lock().expect("Core handle lock poisoned");

    if guard.is_some() {
        return Ok(());
    }

    let base_dir = PathBuf::from(base_dir);
    let handle = runtime().block_on(macksie_core::start_with_key_secret(
        Some(base_dir.clone()),
        &device_type,
        key_secret,
    ))?;

    *guard = Some(handle);
    *BASE_DIR.lock().expect("Core base-dir lock poisoned") = Some(base_dir);

    Ok(())
}

/// Stops the embedded Core if one is running. A no-op if it isn't.
#[uniffi::export]
pub fn stop_core() -> Result<(), CoreFfiError> {
    let handle = HANDLE.lock().expect("Core handle lock poisoned").take();

    let Some(handle) = handle else {
        return Ok(());
    };

    runtime().block_on(handle.stop())?;
    *BASE_DIR.lock().expect("Core base-dir lock poisoned") = None;

    Ok(())
}

/// Returns the bearer token for this process's embedded loopback Core. This
/// is intentionally unavailable until Core is running and never accepts an
/// arbitrary path, so Kotlin cannot use the FFI as a general file reader.
#[uniffi::export]
pub fn local_auth_token() -> Result<String, CoreFfiError> {
    if HANDLE.lock().expect("Core handle lock poisoned").is_none() {
        return Err(CoreFfiError::Failed {
            reason: "Embedded Core is not running".to_string(),
        });
    }
    let base_dir = BASE_DIR
        .lock()
        .expect("Core base-dir lock poisoned")
        .clone()
        .ok_or_else(|| CoreFfiError::Failed {
            reason: "Embedded Core state directory is unavailable".to_string(),
        })?;
    let token = std::fs::read_to_string(base_dir.join("auth-token")).map_err(|error| {
        CoreFfiError::Failed {
            reason: format!("Could not read embedded Core auth token: {error}"),
        }
    })?;
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err(CoreFfiError::Failed {
            reason: "Embedded Core auth token is empty".to_string(),
        });
    }
    Ok(token)
}

/// Whether Core is currently running embedded in this process.
#[uniffi::export]
pub fn is_core_running() -> bool {
    HANDLE.lock().expect("Core handle lock poisoned").is_some()
}

/// Adds an independent recovery slot to the running embedded Core's key
/// envelope. Platform and recovery secrets are consumed in-process and are
/// never persisted by this FFI layer.
#[uniffi::export]
pub fn enable_key_recovery(
    key_secret: String,
    recovery_secret: String,
) -> Result<(), CoreFfiError> {
    let key_secret = Zeroizing::new(key_secret);
    let recovery_secret = Zeroizing::new(recovery_secret);
    if HANDLE.lock().expect("Core handle lock poisoned").is_none() {
        return Err(CoreFfiError::Failed {
            reason: "Embedded Core is not running".to_string(),
        });
    }
    let base_dir = BASE_DIR
        .lock()
        .expect("Core base-dir lock poisoned")
        .clone()
        .ok_or_else(|| CoreFfiError::Failed {
            reason: "Embedded Core state directory is unavailable".to_string(),
        })?;
    macksie_core::crypto::enable_device_key_recovery_with_secret(
        Some(&base_dir),
        &key_secret,
        &recovery_secret,
    )?;
    Ok(())
}

/// Rebinds a restored v3 key envelope to this Android installation before
/// Core starts. The recovery slot remains available after rebinding.
#[uniffi::export]
pub fn recover_keys(
    base_dir: String,
    key_secret: String,
    recovery_secret: String,
) -> Result<(), CoreFfiError> {
    let key_secret = Zeroizing::new(key_secret);
    let recovery_secret = Zeroizing::new(recovery_secret);
    if HANDLE.lock().expect("Core handle lock poisoned").is_some() {
        return Err(CoreFfiError::Failed {
            reason: "Stop embedded Core before rebinding recovered keys".to_string(),
        });
    }
    macksie_core::crypto::recover_device_keys_with_secret(
        Some(PathBuf::from(base_dir).as_path()),
        &key_secret,
        &recovery_secret,
    )?;
    Ok(())
}
