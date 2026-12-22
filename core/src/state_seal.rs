//! The Core's own state files, sealed at rest.
//!
//! Once a Core has opened its device key it registers its data folder
//! here. From then on, the stores that write through [`write`] keep their
//! files sealed (AES-256-GCM) under a key drawn from the device's
//! exchange key, and every reader that goes through [`read`] or
//! [`read_to_string`] opens a sealed file or a plain one alike, so a
//! folder can move from plain to sealed one store at a time.
//!
//! A sealed file is `MKSEAL1\0 || nonce(12) || ciphertext`, bound (as
//! associated data) to its path inside the data folder, so one file's
//! box cannot be swapped in for another's.
//!
//! Only `.json` state is sealed. Left plain on purpose: files read before
//! the device key opens or by other programs ([`PLAIN_NAMES`]), Ivy's own
//! sealed files, append-only `.jsonl` logs, secrets in their own files,
//! and anything that is not JSON (media, saves, repositories).
//!
//! Folders that were never registered (unit tests, tools that only read
//! public files) are written plain, exactly as before.
//!
//! What this protects: a copied disk, a stolen or synced backup of the
//! folder, another program reading it. What it does not: anyone who can
//! run as the owner while the Core is unlocked; the Core opens what it
//! serves. If the device key (`keys.json` and what unlocks it) is lost,
//! the sealed files cannot be opened: set up device-key recovery
//! (`macksie-core keys recovery-enable`).

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf},
    sync::RwLock,
};
use zeroize::Zeroizing;

use crate::error::AppResult;

pub const MAGIC: &[u8; 8] = b"MKSEAL1\0";
const NONCE_BYTES: usize = 12;
const LABEL: &[u8] = b"macksie-state-seal-v1";

type Key = Zeroizing<[u8; 32]>;

/// State that stays plain: read before the device key opens (`keys.json`,
/// `identity.json`, `device.json`, `core.json`), read by other programs
/// (`identity.json` by the public-profile server, `hands.json` by Hands,
/// `leaderboard.json` by the games), or sealed by Ivy itself.
pub const PLAIN_NAMES: &[&str] = &[
    "keys.json",
    "identity.json",
    "device.json",
    "core.json",
    "hands.json",
    "leaderboard.json",
    "ivy.json",
    "ivy_keys.json",
];

/// Whether a file at this path is one this layer seals (by its name).
pub fn is_sealable_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.ends_with(".json") && !PLAIN_NAMES.contains(&name)
}

static FOLDERS: RwLock<Vec<(PathBuf, Key)>> = RwLock::new(Vec::new());

fn derive(exchange_private: &[u8; 32]) -> Key {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, exchange_private);
    let tag = ring::hmac::sign(&key, LABEL);
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(tag.as_ref());
    out
}

/// Lexically tidy a path (no filesystem access: the file may not exist yet).
fn tidy(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Seal this data folder's state from now on, under a key drawn from the
/// device's exchange key. Registering the same folder again replaces its key.
pub fn register(state_dir: &Path, exchange_private: &[u8; 32]) {
    let dir = tidy(state_dir);
    if let Ok(mut folders) = FOLDERS.write() {
        folders.retain(|(known, _)| *known != dir);
        folders.push((dir, derive(exchange_private)));
    }
}

/// Stop sealing this folder (a Core that has stopped).
pub fn unregister(state_dir: &Path) {
    let dir = tidy(state_dir);
    if let Ok(mut folders) = FOLDERS.write() {
        folders.retain(|(known, _)| *known != dir);
    }
}

/// Whether files under `path` are sealed on write.
pub fn is_registered(path: &Path) -> bool {
    key_for(path).is_some()
}

/// The key and the in-folder name a file is bound to.
fn key_for(path: &Path) -> Option<(Key, String)> {
    let path = tidy(path);
    let folders = FOLDERS.read().ok()?;
    folders
        .iter()
        .filter(|(dir, _)| path.starts_with(dir))
        .max_by_key(|(dir, _)| dir.components().count())
        .map(|(dir, key)| {
            let name = path
                .strip_prefix(dir)
                .map(|rest| rest.to_string_lossy().into_owned())
                .unwrap_or_default();
            (key.clone(), name)
        })
}

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

fn aad(name: &str) -> Vec<u8> {
    let mut aad = MAGIC.to_vec();
    aad.extend_from_slice(name.as_bytes());
    aad
}

fn seal_with(key: &[u8; 32], name: &str, plain: &[u8]) -> AppResult<Vec<u8>> {
    let mut nonce = [0u8; NONCE_BYTES];
    UnwrapErr(SysRng).fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(key).expect("a 32-byte key");
    let body = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: &aad(name),
            },
        )
        .map_err(|_| "Could not seal a state file".to_string())?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_BYTES + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&body);
    Ok(out)
}

fn open_with(key: &[u8; 32], name: &str, sealed: &[u8]) -> Result<Vec<u8>, String> {
    if sealed.len() < MAGIC.len() + NONCE_BYTES + 16 {
        return Err("A sealed state file was cut short".to_string());
    }
    let (nonce, body) = sealed[MAGIC.len()..].split_at(NONCE_BYTES);
    let cipher = Aes256Gcm::new_from_slice(key).expect("a 32-byte key");
    cipher
        .decrypt(Nonce::from_slice(nonce), Payload { msg: body, aad: &aad(name) })
        .map_err(|_| {
            "A sealed state file did not open with this Core's device key (or it was changed or moved)."
                .to_string()
        })
}

/// The bytes `path` should rest as: sealed when its folder is registered,
/// otherwise unchanged.
/// Bytes that are already sealed (a restored backup) pass unchanged.
pub fn seal_for(path: &Path, plain: &[u8]) -> AppResult<Vec<u8>> {
    if !is_sealable_name(path) || is_sealed(plain) {
        return Ok(plain.to_vec());
    }
    match key_for(path) {
        Some((key, name)) => seal_with(&key, &name, plain),
        None => Ok(plain.to_vec()),
    }
}

/// Open bytes read from `path`: a sealed box is opened, plain bytes pass.
pub fn open_bytes(path: &Path, bytes: Vec<u8>) -> io::Result<Vec<u8>> {
    if !is_sealed(&bytes) {
        return Ok(bytes);
    }
    let (key, name) = key_for(path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is sealed and this Core has not opened its device key",
                path.display()
            ),
        )
    })?;
    open_with(&key, &name, &bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// `fs::read`, opening a sealed file.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    open_bytes(path, fs::read(path)?)
}

/// `fs::read_to_string`, opening a sealed file.
pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Write `bytes` to `path` (sealed when its folder is registered) through a
/// 0600 temporary file, a sync and one rename.
pub fn write(path: impl AsRef<Path>, bytes: &[u8]) -> AppResult<()> {
    let path = path.as_ref();
    let resting = seal_for(path, bytes)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "state".to_string());
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    if let Err(e) = file.write_all(&resting).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Could not write {}: {e}", tmp.display()));
    }
    drop(file);
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Could not keep {}: {e}", path.display())
    })
}

/// Seal one plain file in place, if its folder is registered and it is not
/// sealed already. The sealed copy is opened and compared before it takes
/// the plain one's place. Returns whether it sealed anything.
pub fn seal_in_place(path: &Path) -> AppResult<bool> {
    if !is_sealable_name(path) || !is_registered(path) || !path.is_file() {
        return Ok(false);
    }
    let plain = fs::read(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    if is_sealed(&plain) {
        return Ok(false);
    }
    let sealed = seal_for(path, &plain)?;
    let check = open_bytes(path, sealed.clone()).map_err(|e| e.to_string())?;
    if check != plain {
        return Err(format!(
            "The sealed copy of {} did not open to the same bytes",
            path.display()
        ));
    }
    write_raw_atomic(path, &sealed)?;
    Ok(true)
}

fn write_raw_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "state".to_string());
    let tmp = path.with_file_name(format!(".{file_name}.{}.seal.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Could not write {}: {e}", tmp.display()));
    }
    drop(file);
    fs::rename(&tmp, path).map_err(|e| format!("Could not keep {}: {e}", path.display()))
}

/// Seal every plain `.json` state file directly in a registered folder (not
/// its subfolders), each checked before it replaces the plain one. Files
/// that fail are named and left as they were.
pub fn seal_folder(state_dir: &Path) -> (usize, Vec<String>) {
    let mut sealed = 0;
    let mut failed = Vec::new();
    let Ok(entries) = fs::read_dir(state_dir) else {
        return (0, failed);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        match seal_in_place(&path) {
            Ok(true) => sealed += 1,
            Ok(false) => {}
            Err(error) => failed.push(error),
        }
    }
    (sealed, failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    #[test]
    fn an_unregistered_folder_writes_plain_and_reads_back() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("notes.json");
        write(&path, b"{\"a\":1}").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{\"a\":1}");
        assert_eq!(read_to_string(&path).unwrap(), "{\"a\":1}");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn a_registered_folder_seals_and_opens_and_binds_each_file_to_its_name() {
        let dir = tempdir().unwrap();
        register(dir.path(), &[3u8; 32]);
        let notes = dir.path().join("notes.json");
        let mail = dir.path().join("sub").join("mail.json");
        write(&notes, b"{\"secret\":\"my words\"}").unwrap();
        write(&mail, b"{\"password\":\"hunter2\"}").unwrap();
        let raw = fs::read(&notes).unwrap();
        assert!(is_sealed(&raw));
        assert!(!raw.windows(8).any(|w| w == b"my words"));
        assert_eq!(read_to_string(&notes).unwrap(), "{\"secret\":\"my words\"}");
        assert_eq!(read(&mail).unwrap(), b"{\"password\":\"hunter2\"}");
        // A box moved under another name does not open.
        fs::copy(&notes, dir.path().join("other.json")).unwrap();
        assert!(read(dir.path().join("other.json")).is_err());
        // Plain files in the same folder still read.
        fs::write(dir.path().join("plain.json"), b"[]").unwrap();
        assert_eq!(read(dir.path().join("plain.json")).unwrap(), b"[]");
        // Another device key opens nothing.
        register(dir.path(), &[4u8; 32]);
        assert!(read(&notes).is_err());
        unregister(dir.path());
        let error = read(&notes).unwrap_err();
        assert!(error.to_string().contains("device key"), "{error}");
    }

    #[test]
    fn sealing_in_place_checks_then_replaces_and_runs_once() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("accounts.json");
        fs::write(&path, b"{\"email\":\"me@example.com\"}").unwrap();
        assert!(
            !seal_in_place(&path).unwrap(),
            "an unregistered folder is left alone"
        );
        register(dir.path(), &[5u8; 32]);
        assert!(seal_in_place(&path).unwrap());
        assert!(!seal_in_place(&path).unwrap(), "already sealed");
        let raw = fs::read(&path).unwrap();
        assert!(!raw.windows(7).any(|w| w == b"example"));
        assert_eq!(read(&path).unwrap(), b"{\"email\":\"me@example.com\"}");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        unregister(dir.path());
    }

    #[test]
    fn startup_and_shared_files_stay_plain_and_only_json_is_sealed() {
        let dir = tempdir().unwrap();
        register(dir.path(), &[8u8; 32]);
        for name in PLAIN_NAMES
            .iter()
            .copied()
            .chain(["auth-token", "events.jsonl", "save.srm"])
        {
            write(dir.path().join(name), b"{\"plain\":true}").unwrap();
            assert!(
                !is_sealed(&fs::read(dir.path().join(name)).unwrap()),
                "{name} stays plain"
            );
        }
        fs::write(dir.path().join("kin.json"), b"{\"name\":\"Ana\"}").unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub").join("deep.json"), b"{}").unwrap();
        let (sealed, failed) = seal_folder(dir.path());
        assert_eq!((sealed, failed.len()), (1, 0), "only kin.json: {failed:?}");
        assert!(is_sealed(&fs::read(dir.path().join("kin.json")).unwrap()));
        assert!(!is_sealed(&fs::read(dir.path().join("keys.json")).unwrap()));
        assert!(!is_sealed(
            &fs::read(dir.path().join("sub").join("deep.json")).unwrap()
        ));
        assert_eq!(
            read(dir.path().join("kin.json")).unwrap(),
            b"{\"name\":\"Ana\"}"
        );
        unregister(dir.path());
    }

    #[test]
    fn sealed_bytes_are_never_sealed_twice() {
        let dir = tempdir().unwrap();
        register(dir.path(), &[9u8; 32]);
        let path = dir.path().join("planner.json");
        write(&path, b"{\"day\":1}").unwrap();
        let once = fs::read(&path).unwrap();
        write(&path, &once).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            once,
            "a restored sealed file is kept as it came"
        );
        assert_eq!(read(&path).unwrap(), b"{\"day\":1}");
        unregister(dir.path());
    }

    #[test]
    fn nested_folders_pick_the_closest_registration() {
        let dir = tempdir().unwrap();
        let inner = dir.path().join("inner");
        register(dir.path(), &[6u8; 32]);
        register(&inner, &[7u8; 32]);
        write(inner.join("x.json"), b"inner").unwrap();
        unregister(dir.path());
        assert_eq!(read(inner.join("x.json")).unwrap(), b"inner");
        unregister(&inner);
    }
}
