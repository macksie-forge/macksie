//! Thin FFI surface exposing the portable `macksie-core` library to Android
//! (via uniffi + cargo-ndk) and any other non-Rust host. Deliberately
//! minimal: just start/stop. Everything else (pairing, sending, connecting,
//! syncing) keeps happening over the same HTTP loopback API the Kotlin
//! `MacksieClient` already speaks to a remote Core — this just makes the
//! Core it's speaking to run inside the same process.
//!
//! Only synchronous calls cross the FFI boundary: a single persistent Tokio
//! runtime is created here and kept alive for the process's lifetime, with
//! `macksie_core::start`/`CoreHandle::stop` run on it via `block_on`.

use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
};
use tokio::runtime::Runtime;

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

    let handle = runtime()
        .block_on(macksie_core::start(Some(PathBuf::from(base_dir)), &device_type))?;

    *guard = Some(handle);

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

    Ok(())
}

/// Whether Core is currently running embedded in this process.
#[uniffi::export]
pub fn is_core_running() -> bool {
    HANDLE.lock().expect("Core handle lock poisoned").is_some()
}
