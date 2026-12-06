//! Local recording with the system ffmpeg: remux the playing stream URL to
//! `~/Videos/Macksie IPTV` without re-encoding. The recorder is independent
//! of playback — stopping playback does not stop a recording.

use std::path::PathBuf;
use std::process::{Child, Command};

/// ffmpeg binary when installed, else `None` (the UI disables recording).
pub fn ffmpeg_path() -> Option<PathBuf> {
    for dir in ["/usr/bin", "/usr/local/bin"] {
        let candidate = PathBuf::from(dir).join("ffmpeg");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join("ffmpeg"))
            .find(|candidate| candidate.is_file())
    })
}

/// `~/Videos/Macksie IPTV`, falling back to the app data dir.
pub fn recordings_dir() -> PathBuf {
    let videos = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Videos"))
        .filter(|dir| dir.is_dir());
    videos
        .map(|dir| dir.join("Macksie IPTV"))
        .unwrap_or_else(|| macksie_iptv::data_dir().join("recordings"))
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().replace(' ', "_");
    trimmed.chars().take(60).collect::<String>()
}

pub struct Recording {
    child: Child,
    pub path: PathBuf,
}

/// Start `ffmpeg -i <url> -c copy` into a timestamped `.ts` file.
pub fn start(url: &str, title: &str) -> Result<Recording, String> {
    let ffmpeg = ffmpeg_path().ok_or("ffmpeg is not installed")?;
    let dir = recordings_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("recordings dir: {e}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = sanitize(title);
    let name = if name.is_empty() {
        "recording".into()
    } else {
        name
    };
    let path = dir.join(format!("{name}_{stamp}.ts"));
    // `allowed_segment_extensions` + `extension_picky` matter: some panels
    // serve HLS segments from extensionless CDN URLs that ffmpeg otherwise
    // refuses to open.
    let child = Command::new(&ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-allowed_segment_extensions",
            "ALL",
            "-extension_picky",
            "0",
            "-i",
            url,
            "-c",
            "copy",
            "-f",
            "mpegts",
            &path.to_string_lossy(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("ffmpeg start: {e}"))?;
    Ok(Recording { child, path })
}

pub fn stop(mut recording: Recording) -> Result<(PathBuf, u64), String> {
    let _ = recording.child.kill();
    let _ = recording.child.wait();
    let bytes = std::fs::metadata(&recording.path)
        .map(|m| m.len())
        .unwrap_or(0);
    Ok((recording.path, bytes))
}

#[derive(Debug, Clone)]
pub struct RecordingFile {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    pub modified: i64,
}

pub fn list() -> Vec<RecordingFile> {
    let dir = recordings_dir();
    let entries =
        std::fs::read_dir(&dir).map(|read| read.filter_map(|entry| entry.ok()).collect::<Vec<_>>());
    let mut files = Vec::new();
    for entry in entries.unwrap_or_default() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("ts") {
            continue;
        }
        let (bytes, modified) = entry
            .metadata()
            .map(|m| {
                (
                    m.len(),
                    m.modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        files.push(RecordingFile {
            name: path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("recording")
                .to_owned(),
            path,
            bytes,
            modified,
        });
    }
    files.sort_by_key(|a| std::cmp::Reverse(a.modified));
    files
}
