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
    scan_games(&retrodeck_roms_dir()?)
}

fn scan_games(roms_dir: &Path) -> Result<Vec<GameEntry>, String> {
    let system_dirs = fs::read_dir(&roms_dir)
        .map_err(|error| format!("Could not read {}: {error}", roms_dir.display()))?;

    let mut games = Vec::new();
    for system_dir in system_dirs {
        let Ok(system_dir) = system_dir else { continue };
        if !system_dir.path().is_dir() {
            continue;
        }
        let system = system_dir.file_name().to_string_lossy().into_owned();

        let Ok(entries) = fs::read_dir(system_dir.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.path().is_file() {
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
    // Authorize the exact entry offered by the scanner. Canonicalizing the
    // library root alone would reject supported external system/file symlinks.
    if !scan_games(&roms_dir)?
        .iter()
        .any(|game| game.system == system && Path::new(&game.path) == requested)
    {
        return Err("That file is not part of the selected RetroDeck system library".to_string());
    }
    let canonical_requested = fs::canonicalize(&requested)
        .map_err(|error| format!("Could not find {}: {error}", requested.display()))?;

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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scanning_follows_system_and_rom_symlinks() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!(
            "macksie-games-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let roms = base.join("roms");
        let external = base.join("external");
        fs::create_dir_all(&roms).unwrap();
        fs::create_dir_all(&external).unwrap();
        fs::write(external.join("game.nes"), b"game").unwrap();
        fs::write(external.join("cover.png"), b"image").unwrap();
        symlink(external.join("game.nes"), external.join("linked.nes")).unwrap();
        symlink(&external, roms.join("nes")).unwrap();
        let games = scan_games(&roms).unwrap();
        assert_eq!(games.len(), 2);
        assert!(games.iter().all(|game| game.system == "nes"));
        assert!(games.iter().any(|game| game.title == "linked"));
        fs::remove_dir_all(base).unwrap();
    }
}
