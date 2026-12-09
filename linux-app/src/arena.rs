//! Kingdom Clash's citizen machinery for the Play surface (DP4).
//!
//! The kingdom's arena shooter (Xonotic + the kingdom pack) lives by
//! the same pattern as Kingdom Kart: the per-machine
//! `~/launch-kingdom-clash.sh` (host writes the session note, stop
//! ends the session AND folds the server score log into the board;
//! house law: megadesk always hosts) and the session note at
//! `<kingdom-arena>/session.txt` in the synced Macksie tree.
//!
//!   arena_session  read the note + the leaderboard store, verbatim
//!   arena_act      run the launcher's host / join / stop mode
//!
//! Xonotic has no join password (verified in KINGDOM-ARENA.md three
//! ways): the server is unlisted and the note is the invitation, so
//! join needs no word and this module never invents one. The note
//! and the board are read, never written, from here — the launcher
//! and the board's keeper are their only writers.

use std::{
    fs,
    path::PathBuf,
    process::Command,
};

#[derive(serde::Serialize)]
pub struct ArenaSession {
    /// The session note exactly as the host launcher wrote it
    /// (key=value lines), or None when nobody is hosting.
    pub note_text: Option<String>,
    /// leaderboard/leaderboard.json parsed as it stands, or None.
    pub board: Option<serde_json::Value>,
    /// Where the kingdom-arena folder was found, for the page's words.
    pub arena_home: Option<String>,
}

/// The kingdom-arena folder on this machine: the per-machine
/// override file the launcher itself honours
/// (`~/.kingdom-arena-home`, how minidesk points at its USB750 sync
/// copy), else the megadesk home of the synced tree.
fn arena_home() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if let Ok(text) = fs::read_to_string(home.join(".kingdom-arena-home")) {
        let path = PathBuf::from(text.trim());
        if path.is_dir() {
            return Some(path);
        }
    }
    let default = PathBuf::from("/mnt/STORAGE/Macksie/kingdom-arena");
    if default.is_dir() {
        return Some(default);
    }
    // A synced Macksie tree under the member's own home, if one stands.
    let local = home.join("Macksie").join("kingdom-arena");
    if local.is_dir() {
        return Some(local);
    }
    None
}

#[tauri::command]
pub async fn arena_session() -> Result<ArenaSession, String> {
    let Some(home) = arena_home() else {
        return Ok(ArenaSession {
            note_text: None,
            board: None,
            arena_home: None,
        });
    };
    let note_text = fs::read_to_string(home.join("session.txt")).ok();
    let board = fs::read_to_string(home.join("leaderboard").join("leaderboard.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    Ok(ArenaSession {
        note_text,
        board,
        arena_home: Some(home.to_string_lossy().into_owned()),
    })
}

/// The launcher's path on this desk, or the plain refusal the page
/// shows when this desk cannot run the arena's machinery.
fn clash_launcher() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is unavailable")?;
    let launcher = home.join("launch-kingdom-clash.sh");
    if !launcher.is_file() {
        return Err(
            "This desk has no Kingdom Clash launcher (~/launch-kingdom-clash.sh), so it cannot run the arena from here."
                .to_string(),
        );
    }
    Ok(launcher)
}

/// Run one bounded launcher act (host / stop) and carry the
/// launcher's own words back.
fn run_clash_act(mode: &str) -> Result<String, String> {
    let launcher = clash_launcher()?;
    let output = Command::new(&launcher)
        .arg(mode)
        .output()
        .map_err(|error| format!("The arena launcher could not run: {error}"))?;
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

/// Act through the house launcher: `host` stands a session up,
/// `stop` ends it and updates the board from the server score log,
/// `join` starts this desk's client at the note's address (the
/// client is a game, not a bounded act, so it is spawned and its
/// pid reported — the launcher reads the note itself).
#[tauri::command]
pub async fn arena_act(mode: String) -> Result<String, String> {
    match mode.as_str() {
        "host" | "stop" => {
            tokio::task::spawn_blocking(move || run_clash_act(&mode))
                .await
                .map_err(|error| format!("The arena launcher could not run: {error}"))?
        }
        "join" => {
            let launcher = clash_launcher()?;
            let child = Command::new(&launcher)
                .arg("join")
                .spawn()
                .map_err(|error| format!("The arena launcher could not run: {error}"))?;
            let pid = child.id();
            drop(child);
            Ok(format!(
                "Xonotic is opening at the host's address (process {pid})."
            ))
        }
        _ => Err("The arena acts are host, join, and stop.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_home_resolution_never_invents_a_folder() {
        // Whatever this machine holds, the answer is either a real
        // directory or None — never a made-up path.
        if let Some(home) = arena_home() {
            assert!(home.is_dir());
        }
    }
}
