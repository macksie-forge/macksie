//! Secret Service credentials via the `secret-tool` CLI (no -devel headers
//! needed). Passwords never touch SQLite; the DB holds only non-secret
//! playlist metadata. Collection: `login`. Attributes per playlist item:
//! `application=macksie-iptv`, `playlist_id=<rowid>`, `kind=m3u|xtream`.

use std::process::Command;

pub fn item_label(playlist_id: i64, name: &str) -> String {
    format!("macksie-iptv playlist {playlist_id} ({name})")
}

/// Store or replace the secret for one playlist. `payload` is the password
/// (Xtream) or empty for URL/file playlists that need no secret.
pub fn store_secret(playlist_id: i64, name: &str, secret: &str) -> Result<(), String> {
    let label = item_label(playlist_id, name);
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label",
            &label,
            "application",
            "macksie-iptv",
            "playlist_id",
            &playlist_id.to_string(),
            "kind",
            "playlist-secret",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("secret-tool store spawn failed: {e}"))?;
    use std::io::Write;
    child
        .stdin
        .as_mut()
        .ok_or("secret-tool stdin unavailable".to_string())?
        .write_all(secret.as_bytes())
        .map_err(|e| format!("secret-tool stdin write failed: {e}"))?;
    let output = child
        .wait_with_output()
        .map_err(|e| format!("secret-tool store wait failed: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "secret-tool store failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub fn lookup_secret(playlist_id: i64) -> Result<Option<String>, String> {
    let output = Command::new("secret-tool")
        .args([
            "lookup",
            "application",
            "macksie-iptv",
            "playlist_id",
            &playlist_id.to_string(),
            "kind",
            "playlist-secret",
        ])
        .output()
        .map_err(|e| format!("secret-tool lookup spawn failed: {e}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    Ok(Some(text))
}

pub fn clear_secret(playlist_id: i64) -> Result<(), String> {
    let output = Command::new("secret-tool")
        .args([
            "clear",
            "application",
            "macksie-iptv",
            "playlist_id",
            &playlist_id.to_string(),
            "kind",
            "playlist-secret",
        ])
        .output()
        .map_err(|e| format!("secret-tool clear spawn failed: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "secret-tool clear failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}
