use crate::error::AppResult;
use std::{
    env,
    path::{Path, PathBuf},
};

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
