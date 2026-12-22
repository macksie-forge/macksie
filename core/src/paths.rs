use crate::error::AppResult;
use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

/// Writes a state file with owner-only permissions regardless of the process
/// umask. This is the shared creation path for identity, device, config,
/// caches, and restored private state.
pub(crate) fn write_private_file(path: &Path, contents: impl AsRef<[u8]>) -> AppResult<()> {
    let contents = crate::state_seal::seal_for(path, contents.as_ref())?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid private state path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
    file.write_all(contents.as_ref())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

/// Atomically replaces private state by writing and syncing an owner-only
/// sibling file before rename. A crash leaves either the previous complete
/// file or the new complete file, never a truncated secret.
///
/// In a data folder whose device key is open, `.json` state is sealed on
/// the way down (see `state_seal`); read it back with `state_seal::read`.
pub(crate) fn write_private_file_atomic(path: &Path, contents: impl AsRef<[u8]>) -> AppResult<()> {
    let contents = crate::state_seal::seal_for(path, contents.as_ref())?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid private state path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("Invalid private state filename: {}", path.display()))?;
    let temporary = parent.join(format!(".{file_name}.tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| -> AppResult<()> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not create {}: {error}", temporary.display()))?;
        file.write_all(contents.as_ref())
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
        let directory = OpenOptions::new()
            .read(true)
            .open(parent)
            .map_err(|error| format!("Could not open {} for sync: {error}", parent.display()))?;
        directory
            .sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", parent.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Creates (or repairs) the Core state directory before any state is loaded.
/// The directory contains identity metadata, relationship state, private
/// messages, and device keys, so inherited umasks are not an adequate
/// boundary. Existing direct child files are tightened as part of startup;
/// module-owned subdirectories retain their own least-authority policies.
pub(crate) fn secure_state_dir(base_dir: Option<&Path>) -> AppResult<PathBuf> {
    let directory = state_dir(base_dir)?;
    fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("Could not secure {}: {error}", directory.display()))?;

    let entries = fs::read_dir(&directory)
        .map_err(|error| format!("Could not inspect {}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Could not inspect an entry in {}: {error}",
                directory.display()
            )
        })?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Could not inspect {}: {error}", entry.path().display()))?;
        if file_type.is_file() {
            fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Could not secure {}: {error}", entry.path().display()))?;
        }
    }

    Ok(directory)
}

/// Resolves the directory Macksie stores its state in. When `base_dir` is
/// given (an embedding host — Tauri, Android — providing its own private
/// data directory), state lives directly under it. Otherwise falls back to
/// `$HOME/.config/macksie`, preserving today's desktop/server behavior.
pub fn state_dir(base_dir: Option<&Path>) -> AppResult<PathBuf> {
    if let Some(base_dir) = base_dir {
        return Ok(base_dir.to_path_buf());
    }

    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    Ok(PathBuf::from(home).join(".config").join("macksie"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn startup_repairs_state_directory_and_file_permissions() {
        let parent = tempdir().expect("temporary directory");
        let state = parent.path().join("macksie");
        fs::create_dir(&state).expect("create state directory");
        fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).expect("loosen directory");
        let file = state.join("core.json.bak-test");
        fs::write(&file, "state").expect("write state file");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).expect("loosen file");

        secure_state_dir(Some(&state)).expect("secure state");

        assert_eq!(
            fs::metadata(&state).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn private_writer_ignores_loose_ambient_permissions() {
        let directory = tempdir().expect("temporary directory");
        let file = directory.path().join("nested/identity.json");

        write_private_file(&file, b"private").expect("write private file");

        assert_eq!(crate::state_seal::read(&file).unwrap(), b"private");
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn atomic_private_writer_replaces_complete_owner_only_file() {
        let directory = tempdir().expect("temporary directory");
        let file = directory.path().join("keys.json");
        write_private_file(&file, b"old").expect("write old value");

        write_private_file_atomic(&file, b"new-complete-value").expect("atomic replace");

        assert_eq!(
            crate::state_seal::read(&file).unwrap(),
            b"new-complete-value"
        );
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
