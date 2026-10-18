//! Local ROM library scanning and launching.
//!
//! Deliberately outside Core/the Keep: this is a personal, single-device
//! convenience (browse and launch files already on this machine's disk),
//! not identity-scoped state, a signed event, or something another device
//! should see. It never claims to be a Ward.
//!
//! RetroDeck (<https://retrodeck.net>, GPL-3.0, installed as a Flatpak)
//! already solves emulator/core selection for every supported system —
//! this module does not reimplement that. It only lists what RetroDeck's
//! own configured ROM library already contains and hands a chosen file to
//! RetroDeck's own documented CLI launch interface
//! (`flatpak run net.retrodeck.retrodeck -s <system> <path>`).

use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const RETRODECK_FLATPAK_ID: &str = "net.retrodeck.retrodeck";

/// File extensions that show up in a RetroDeck system folder but are not
/// launchable game content — companion/metadata files, not ROMs.
const IGNORED_EXTENSIONS: &[&str] = &[
    "txt", "xml", "cfg", "db", "ini", "png", "jpg", "jpeg", "srm", "state",
];

#[derive(Clone, Debug, Serialize)]
pub struct GameEntry {
    /// The RetroDeck system code — also the ROM's parent folder name (e.g.
    /// "nes", "ps2") and exactly what RetroDeck's `-s` flag expects.
    pub system: String,
    pub title: String,
    pub path: String,
}

/// Reads `roms_path` out of RetroDeck's own config file rather than
/// hardcoding a path — RetroDeck lets the user relocate its library, and
/// this stays correct if they do.
fn retrodeck_roms_dir() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;
    let config_path = PathBuf::from(&home)
        .join(".var/app")
        .join(RETRODECK_FLATPAK_ID)
        .join("config/retrodeck/retrodeck.json");

    let text = fs::read_to_string(&config_path).map_err(|_| {
        "RetroDeck is not installed or has not been set up yet — install and run it once, then come back here.".to_string()
    })?;

    let config: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Could not read RetroDeck's configuration: {error}"))?;

    let roms_path = config
        .get("roms_path")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "RetroDeck's configuration has no roms_path set".to_string())?;

    Ok(PathBuf::from(roms_path))
}

/// Lists every launchable file under RetroDeck's configured ROM library,
/// one directory level deep (each direct child of `roms_path` is a system
/// folder; RetroDeck itself may symlink that folder to a differently-named
/// real directory, which `fs::read_dir` follows transparently).
#[tauri::command]
pub async fn list_games() -> Result<Vec<GameEntry>, String> {
    let roms_dir = retrodeck_roms_dir()?;

    let system_dirs = fs::read_dir(&roms_dir)
        .map_err(|error| format!("Could not read {}: {error}", roms_dir.display()))?;

    let mut games = Vec::new();
    for system_dir in system_dirs {
        let Ok(system_dir) = system_dir else { continue };
        if !system_dir.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let system = system_dir.file_name().to_string_lossy().into_owned();

        let Ok(entries) = fs::read_dir(system_dir.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            let path = entry.path();
            if is_ignored(&path) {
                continue;
            }
            let Some(title) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };

            games.push(GameEntry {
                system: system.clone(),
                title: title.to_string(),
                path: path.to_string_lossy().into_owned(),
            });
        }
    }

    games.sort_by(|a, b| a.title.cmp(&b.title));
    Ok(games)
}

fn is_ignored(path: &Path) -> bool {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return true;
    };
    if file_name.starts_with('.') {
        return true;
    }
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => IGNORED_EXTENSIONS
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(extension)),
        None => true,
    }
}

/// Launches a game exactly the way RetroDeck's own CLI documents:
/// `flatpak run net.retrodeck.retrodeck -s <system> <path>`. Passing `-s`
/// explicitly matters — without it, RetroDeck can fail to detect the system
/// from the path alone and blocks on a GUI prompt instead of just playing.
#[tauri::command]
pub async fn launch_game(system: String, path: String) -> Result<u32, String> {
    let roms_dir = retrodeck_roms_dir()?;
    let requested = PathBuf::from(&path);

    // The library only ever offers paths under RetroDeck's own ROM
    // directory (see `list_games`); refuse anything else rather than trust
    // whatever the caller happened to send.
    let canonical_roms_dir = fs::canonicalize(&roms_dir)
        .map_err(|error| format!("Could not resolve {}: {error}", roms_dir.display()))?;
    let canonical_requested = fs::canonicalize(&requested)
        .map_err(|error| format!("Could not find {}: {error}", requested.display()))?;
    if !canonical_requested.starts_with(&canonical_roms_dir) {
        return Err("That file is not part of the RetroDeck library".to_string());
    }

    if !system
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
    {
        return Err("Invalid system identifier".to_string());
    }

    let child = Command::new("flatpak")
        .args(["run", RETRODECK_FLATPAK_ID, "-s", &system])
        .arg(&canonical_requested)
        .spawn()
        .map_err(|error| format!("Failed to launch RetroDeck: {error}"))?;

    let pid = child.id();
    drop(child);
    Ok(pid)
}
