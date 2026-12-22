//! Host credential-store access for device-key wrapping secrets.
//!
//! Linux uses the freedesktop Secret Service through `secret-tool`. Secrets
//! are read from stdout only for lookup and sent through stdin for storage;
//! they are never command arguments or state-directory files.

use crate::error::AppResult;
#[cfg(target_os = "linux")]
use crate::paths::state_dir;
#[cfg(target_os = "linux")]
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
#[cfg(target_os = "linux")]
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
#[cfg(target_os = "linux")]
use sha2::{Digest, Sha256};
use std::path::Path;
#[cfg(target_os = "linux")]
use std::{
    io::Write,
    process::{Command, Stdio},
};
#[cfg(target_os = "linux")]
use zeroize::Zeroize;
use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
const SERVICE_ATTRIBUTE: &str = "macksie-device-keys";
#[cfg(target_os = "linux")]
const SECRET_TOOL: &str = "secret-tool";
#[cfg(target_os = "linux")]
const MAX_SECRET_BYTES: usize = 1024;
#[cfg(target_os = "linux")]
const SYSTEMD_CREDENTIAL_NAME: &str = "macksie-key-passphrase";

#[cfg(target_os = "linux")]
fn systemd_credential(directory: &Path) -> AppResult<Option<Zeroizing<String>>> {
    let path = directory.join(SYSTEMD_CREDENTIAL_NAME);
    if !path.exists() {
        return Ok(None);
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Could not inspect the system credential: {error}"))?;
    if metadata.len() == 0 || metadata.len() > MAX_SECRET_BYTES as u64 {
        return Err("System device-key credential has an invalid size".to_string());
    }
    let mut secret = Zeroizing::new(
        crate::state_seal::read_to_string(&path)
            .map_err(|error| format!("Could not read the system credential: {error}"))?,
    );
    while secret.ends_with(['\r', '\n']) {
        secret.pop();
    }
    if secret.is_empty() {
        return Err("System device-key credential is empty".to_string());
    }
    Ok(Some(secret))
}

#[cfg(target_os = "linux")]
fn environment_credential() -> AppResult<Option<Zeroizing<String>>> {
    let Some(directory) = std::env::var_os("CREDENTIALS_DIRECTORY") else {
        return Ok(None);
    };
    systemd_credential(Path::new(&directory))
}

#[cfg(target_os = "linux")]
fn state_account(base_dir: Option<&Path>) -> AppResult<String> {
    let state = state_dir(base_dir)?;
    let normalized = state
        .canonicalize()
        .unwrap_or(state)
        .to_string_lossy()
        .into_owned();
    let digest = Sha256::digest(normalized.as_bytes());
    Ok(format!("state-{}", URL_SAFE_NO_PAD.encode(digest)))
}

/// Looks up this state directory's secret. An unavailable/locked collection
/// is reported as `None`; encrypted `keys.json` will then fail closed in the
/// crypto loader with its normal locked-state message.
#[cfg(target_os = "linux")]
pub(crate) fn lookup(base_dir: Option<&Path>) -> AppResult<Option<Zeroizing<String>>> {
    if let Some(secret) = environment_credential()? {
        return Ok(Some(secret));
    }
    lookup_with_program(base_dir, Path::new(SECRET_TOOL))
}

#[cfg(target_os = "linux")]
fn lookup_with_program(
    base_dir: Option<&Path>,
    program: &Path,
) -> AppResult<Option<Zeroizing<String>>> {
    let account = state_account(base_dir)?;
    let output = match Command::new(program)
        .args(["lookup", "service", SERVICE_ATTRIBUTE, "account", &account])
        .stderr(Stdio::null())
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Could not access the Linux keyring: {error}")),
    };
    if !output.status.success() {
        return Ok(None);
    }
    if output.stdout.len() > MAX_SECRET_BYTES {
        return Err("Linux keyring returned an oversized Macksie secret".to_string());
    }
    let mut secret = Zeroizing::new(
        String::from_utf8(output.stdout)
            .map_err(|_| "Linux keyring returned a non-text Macksie secret".to_string())?,
    );
    while secret.ends_with(['\r', '\n']) {
        secret.pop();
    }
    if secret.is_empty() {
        return Err("Linux keyring returned an empty Macksie secret".to_string());
    }
    Ok(Some(secret))
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn lookup(_base_dir: Option<&Path>) -> AppResult<Option<Zeroizing<String>>> {
    Ok(None)
}

/// Returns an existing Linux keyring secret or creates a random one. This is
/// called only by the explicit `keys protect` command, never normal startup.
#[cfg(target_os = "linux")]
pub(crate) fn provision(base_dir: Option<&Path>) -> AppResult<Zeroizing<String>> {
    if let Some(secret) = environment_credential()? {
        return Ok(secret);
    }
    provision_with_program(base_dir, Path::new(SECRET_TOOL))
}

#[cfg(target_os = "linux")]
fn provision_with_program(base_dir: Option<&Path>, program: &Path) -> AppResult<Zeroizing<String>> {
    if let Some(secret) = lookup_with_program(base_dir, program)? {
        return Ok(secret);
    }
    let account = state_account(base_dir)?;
    let mut random = [0_u8; 32];
    UnwrapErr(SysRng).fill_bytes(&mut random);
    let secret = Zeroizing::new(URL_SAFE_NO_PAD.encode(random));
    random.zeroize();

    let mut child = Command::new(program)
        .args([
            "store",
            "--label=Macksie device key protection",
            "service",
            SERVICE_ATTRIBUTE,
            "account",
            &account,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not open the Linux keyring: {error}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Could not send a secret to the Linux keyring".to_string())?;
    stdin
        .write_all(secret.as_bytes())
        .map_err(|error| format!("Could not store the Linux keyring secret: {error}"))?;
    drop(stdin);
    let status = child
        .wait()
        .map_err(|error| format!("Could not finish Linux keyring storage: {error}"))?;
    if !status.success() {
        return Err(
            "Linux keyring refused the Macksie secret; unlock the keyring and retry".to_string(),
        );
    }
    Ok(secret)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn provision(_base_dir: Option<&Path>) -> AppResult<Zeroizing<String>> {
    Err("OS-keyring provisioning is currently available only on Linux".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    #[test]
    fn account_is_stable_and_does_not_disclose_the_state_path() {
        let directory = tempdir().unwrap();
        let first = state_account(Some(directory.path())).unwrap();
        let second = state_account(Some(directory.path())).unwrap();
        assert_eq!(first, second);
        assert!(first.starts_with("state-"));
        assert_eq!(first.len(), 49);
        assert!(!first.contains(&directory.path().to_string_lossy().into_owned()));
    }

    #[test]
    fn provisioning_sends_the_secret_over_stdin_not_arguments() {
        let directory = tempdir().unwrap();
        let program = directory.path().join("fake-secret-tool");
        std::fs::write(
            &program,
            "#!/bin/sh\nif [ \"$1\" = lookup ]; then exit 1; fi\nprintf '%s\\n' \"$@\" > \"$0.args\"\nIFS= read -r secret\nprintf '%s' \"$secret\" > \"$0.stdin\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();

        let secret = provision_with_program(Some(directory.path()), &program).unwrap();
        let arguments =
            crate::state_seal::read_to_string(format!("{}.args", program.display())).unwrap();
        let stdin =
            crate::state_seal::read_to_string(format!("{}.stdin", program.display())).unwrap();

        assert_eq!(stdin, secret.as_str());
        assert!(!arguments.contains(secret.as_str()));
        assert!(arguments.contains("store"));
        assert!(arguments.contains("macksie-device-keys"));
    }

    #[test]
    fn systemd_credential_is_bounded_and_trimmed() {
        let directory = tempdir().unwrap();
        std::fs::write(
            directory.path().join(SYSTEMD_CREDENTIAL_NAME),
            "host-protected-random-secret\n",
        )
        .unwrap();
        assert_eq!(
            systemd_credential(directory.path())
                .unwrap()
                .unwrap()
                .as_str(),
            "host-protected-random-secret"
        );
        std::fs::write(directory.path().join(SYSTEMD_CREDENTIAL_NAME), "").unwrap();
        assert!(systemd_credential(directory.path()).is_err());
    }
}
