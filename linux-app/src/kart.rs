//! Kingdom Kart's citizen machinery for the Play surface (DP1).
//!
//! Kingdom Kart is not a shelf entry that happens to have buttons:
//! its host/join life runs on the house's own machinery — the
//! per-machine `~/launch-kingdom-kart.sh` (host / night modes write
//! the session note; house law: megadesk always hosts) and the
//! session note itself at `<kingdom-kart>/session.txt` in the synced
//! Macksie tree, which the joiner's launcher reads. This module is
//! the desktop shell's hands on that machinery and nothing more:
//!
//!   kart_session  read the note + the leaderboard store, verbatim
//!   kart_host     run the launcher's host / night mode on this desk
//!   kart_join     connect SuperTuxKart directly to a host address
//!                 with a session word the member typed
//!
//! The note and the board are read, never written, from here — the
//! launcher and the board's keeper are their only writers.

use std::{
    fs,
    path::PathBuf,
    process::Command,
};

#[derive(serde::Serialize)]
pub struct KartSession {
    /// The session note exactly as the host launcher wrote it
    /// (key=value lines), or None when nobody is hosting.
    pub note_text: Option<String>,
    /// leaderboard.json parsed as it stands, or None.
    pub board: Option<serde_json::Value>,
    /// Where the kingdom-kart folder was found, for the page's words.
    pub kart_home: Option<String>,
}

/// The kingdom-kart folder on this machine: the per-machine override
/// file the launcher itself honours (`~/.kingdom-kart-home`, how
/// minidesk points at its USB750 sync copy), else the megadesk home
/// of the synced tree.
fn kart_home() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if let Ok(text) = fs::read_to_string(home.join(".kingdom-kart-home")) {
        let path = PathBuf::from(text.trim());
        if path.is_dir() {
            return Some(path);
        }
    }
    let default = PathBuf::from("/mnt/STORAGE/Macksie/kingdom-kart");
    if default.is_dir() {
        return Some(default);
    }
    // A synced Macksie tree under the member's own home, if one stands.
    let local = home.join("Macksie").join("kingdom-kart");
    if local.is_dir() {
        return Some(local);
    }
    None
}

#[tauri::command]
pub async fn kart_session() -> Result<KartSession, String> {
    let Some(home) = kart_home() else {
        return Ok(KartSession {
            note_text: None,
            board: None,
            kart_home: None,
        });
    };
    let note_text = fs::read_to_string(home.join("session.txt")).ok();
    let board = fs::read_to_string(home.join("leaderboard.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    Ok(KartSession {
        note_text,
        board,
        kart_home: Some(home.to_string_lossy().into_owned()),
    })
}

/// Host through the house launcher: `host` stands a session up,
/// `night` starts a game night. Both write the session note; this
/// command only speaks the mode and carries the launcher's own words
/// back. (The launcher itself refuses to host anywhere but megadesk.)
#[tauri::command]
pub async fn kart_host(mode: String) -> Result<String, String> {
    if mode != "host" && mode != "night" {
        return Err("Hosting is either a session or a race night.".to_string());
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is unavailable")?;
    let launcher = home.join("launch-kingdom-kart.sh");
    if !launcher.is_file() {
        return Err(
            "This desk has no Kingdom Kart launcher (~/launch-kingdom-kart.sh), so it cannot host."
                .to_string(),
        );
    }
    let output = tokio::task::spawn_blocking(move || {
        Command::new(&launcher).arg(&mode).output()
    })
    .await
    .map_err(|error| format!("The host launcher could not run: {error}"))?
    .map_err(|error| format!("The host launcher could not run: {error}"))?;
    let words = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(words.trim().to_string())
    } else {
        Err(words.trim().to_string())
    }
}

/// Close what hosting opened (DP4): `stop` ends a session and folds
/// its log into the board; `night-end` closes a race night the same
/// way and writes the night's results card. Both are the launcher's
/// own acts; this command only speaks the mode and carries the
/// launcher's words back.
#[tauri::command]
pub async fn kart_close(mode: String) -> Result<String, String> {
    if mode != "stop" && mode != "night-end" {
        return Err("Closing is either stop or night-end.".to_string());
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is unavailable")?;
    let launcher = home.join("launch-kingdom-kart.sh");
    if !launcher.is_file() {
        return Err(
            "This desk has no Kingdom Kart launcher (~/launch-kingdom-kart.sh), so it cannot close a session."
                .to_string(),
        );
    }
    let output = tokio::task::spawn_blocking(move || {
        Command::new(&launcher).arg(&mode).output()
    })
    .await
    .map_err(|error| format!("The host launcher could not run: {error}"))?
    .map_err(|error| format!("The host launcher could not run: {error}"))?;
    let words = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(words.trim().to_string())
    } else {
        Err(words.trim().to_string())
    }
}

/// Join a host directly: SuperTuxKart's own direct-connect, with the
/// address and session word the member typed on the Kart page. The
/// address is validated here as well as in the page (a host or
/// host:port of plain address characters) — it becomes a process
/// argument, never a shell line.
#[tauri::command]
pub async fn kart_join(address: String, password: String) -> Result<u32, String> {
    let connect_now = validate_connect_address(&address)?;
    if password.trim().is_empty() {
        return Err("Write the session word first — the word the host's page shows.".to_string());
    }
    let child = Command::new("flatpak")
        .args([
            "run",
            "net.supertuxkart.SuperTuxKart",
            &format!("--connect-now={connect_now}"),
            &format!("--server-password={}", password.trim()),
        ])
        .spawn()
        .map_err(|error| format!("SuperTuxKart could not start: {error}"))?;
    let pid = child.id();
    drop(child);
    Ok(pid)
}

/// `host` or `host:port` of address characters, the kingdom port
/// (2760) supplied when the member wrote no port.
fn validate_connect_address(address: &str) -> Result<String, String> {
    let text = address.trim();
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() => {
            (host, port)
        }
        _ => (text, "2760"),
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        return Err(
            "That address does not read as a host address. It should look like 192.168.1.138 or 192.168.1.138:2760."
                .to_string(),
        );
    }
    let port_number: u32 = port
        .parse()
        .map_err(|_| "That port is not a port a game can stand on.".to_string())?;
    if port_number == 0 || port_number > 65535 {
        return Err("That port is not a port a game can stand on.".to_string());
    }
    Ok(format!("{host}:{port_number}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_address_defaults_to_the_kingdom_port() {
        assert_eq!(
            validate_connect_address("192.168.1.138").unwrap(),
            "192.168.1.138:2760"
        );
        assert_eq!(
            validate_connect_address("100.83.0.94:2760").unwrap(),
            "100.83.0.94:2760"
        );
        assert!(validate_connect_address("not an address!").is_err());
        assert!(validate_connect_address("host:99999").is_err());
        assert!(validate_connect_address("").is_err());
    }
}
