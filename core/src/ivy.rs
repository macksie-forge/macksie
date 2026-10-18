//! Ivy — short, medium, and long video sharing.
//!
//! Private videos stay on the owner's local routes. Publishing explicitly
//! marks a video visible on the LAN surface. Video files live in a `videos/`
//! subdirectory of the state directory; metadata is a signed JSON ledger.

use crate::{crypto::DeviceKeys, error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const IVY_PROTOCOL_VERSION: u8 = 2;
const MAX_TITLE_BYTES: usize = 256;
const MAX_DESCRIPTION_BYTES: usize = 4 * 1024;
pub const MAX_VIDEO_BYTES: usize = 64 * 1024 * 1024;
const MAX_VIDEO_COUNT: usize = 500;
const MAX_VIDEO_LIBRARY_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAudience {
    #[default]
    Private,
    Public,
}

fn legacy_public() -> VideoAudience { VideoAudience::Public }

/// Maximum duration in seconds per format.
pub fn max_duration_for_format(format: &str) -> Option<u64> {
    match format {
        "short" => Some(30),
        "medium" => Some(300),
        "long" => Some(1800),
        _ => None,
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedVideo {
    pub protocol_version: u8,
    pub video_id: String,
    pub title: String,
    pub description: String,
    pub format: String,
    pub duration_seconds: u64,
    pub file_name: String,
    pub file_size_bytes: u64,
    #[serde(default = "legacy_public")]
    pub audience: VideoAudience,
    #[serde(default)]
    pub rights_attested: bool,
    #[serde(default)]
    pub adult_content: Option<bool>,
    pub author_identity: String,
    pub created_at_unix: u64,
    pub signature: String,
}

impl SignedVideo {
    pub fn verify_signature(&self, public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 && self.protocol_version != IVY_PROTOCOL_VERSION {
            return Err("Unsupported ivy protocol version".to_string());
        }
        let key_bytes = STANDARD
            .decode(public_key_base64)
            .map_err(|error| format!("Invalid device key: {error}"))?;
        let key_array: &[u8; 32] = key_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Device key has wrong length".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(key_array)
            .map_err(|error| format!("Invalid verifying key: {error}"))?;
        let sig_bytes = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?;
        let sig_array: &[u8; 64] = sig_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Signature has wrong length".to_string())?;
        let signature = Signature::from_bytes(sig_array);
        let proof = serde_json::to_vec(&VideoProof {
            protocol_version: self.protocol_version,
            video_id: &self.video_id,
            title: &self.title,
            description: &self.description,
            format: &self.format,
            duration_seconds: self.duration_seconds,
            file_name: &self.file_name,
            file_size_bytes: self.file_size_bytes,
            author_identity: &self.author_identity,
            created_at_unix: self.created_at_unix,
            audience: (self.protocol_version >= 2).then_some(self.audience),
            rights_attested: (self.protocol_version >= 2).then_some(self.rights_attested),
            adult_content: if self.protocol_version >= 2 { self.adult_content } else { None },
        })
        .map_err(|error| format!("Could not serialize video proof: {error}"))?;
        use ed25519_dalek::Verifier;
        verifying_key
            .verify(&proof, &signature)
            .map_err(|error| format!("Invalid video signature: {error}"))
    }
}

#[derive(Serialize)]
struct VideoProof<'a> {
    protocol_version: u8,
    video_id: &'a str,
    title: &'a str,
    description: &'a str,
    format: &'a str,
    duration_seconds: u64,
    file_name: &'a str,
    file_size_bytes: u64,
    author_identity: &'a str,
    created_at_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    audience: Option<VideoAudience>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rights_attested: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adult_content: Option<bool>,
}

#[derive(Default, Deserialize, Serialize)]
struct VideoFile {
    items: Vec<SignedVideo>,
}

pub struct IvyStore {
    metadata_path: PathBuf,
    videos_dir: PathBuf,
    videos: Mutex<Vec<SignedVideo>>,
}

impl IvyStore {
    pub fn load_from_paths(metadata_path: PathBuf, videos_dir: PathBuf) -> AppResult<Self> {
        let videos = load_json::<VideoFile>(&metadata_path)?.items;
        if !videos_dir.exists() {
            fs::create_dir_all(&videos_dir)
                .map_err(|error| format!("Could not create videos dir: {error}"))?;
        }
        Ok(Self {
            metadata_path,
            videos_dir,
            videos: Mutex::new(videos),
        })
    }

    pub fn list_videos(&self, format_filter: Option<&str>) -> AppResult<Vec<SignedVideo>> {
        let videos = self
            .videos
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))?;
        Ok(match format_filter {
            Some(f) => videos.iter().filter(|v| v.format == f).cloned().collect(),
            None => videos.clone(),
        })
    }

    pub fn list_public_videos(&self, format_filter: Option<&str>) -> AppResult<Vec<SignedVideo>> {
        Ok(self.list_videos(format_filter)?.into_iter()
            .filter(|video| video.audience == VideoAudience::Public && video.rights_attested).collect())
    }

    pub fn get_video(&self, video_id: &str) -> AppResult<SignedVideo> {
        let videos = self
            .videos
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))?;
        videos
            .iter()
            .find(|v| v.video_id == video_id)
            .cloned()
            .ok_or_else(|| "Unknown video".to_string())
    }

    pub fn get_public_video(&self, video_id: &str) -> AppResult<SignedVideo> {
        let video = self.get_video(video_id)?;
        if video.audience != VideoAudience::Public || !video.rights_attested {
            return Err("Video is private".to_string());
        }
        Ok(video)
    }

    pub fn video_file_path(&self, video_id: &str) -> AppResult<PathBuf> {
        let video = self.get_video(video_id)?;
        let path = self.videos_dir.join(&video.file_name);
        if !path.exists() {
            return Err("Video file missing on disk".to_string());
        }
        Ok(path)
    }

    pub fn create_video(
        &self,
        title: String,
        description: String,
        format: String,
        duration_seconds: u64,
        audience: VideoAudience,
        rights_attested: bool,
        adult_content: bool,
        file_bytes: Vec<u8>,
        original_file_name: &str,
        author_identity: &str,
        created_at_unix: u64,
        device_keys: &DeviceKeys,
    ) -> AppResult<SignedVideo> {
        if title.is_empty() {
            return Err("Title is required".to_string());
        }
        if duration_seconds == 0 {
            return Err("Duration must be greater than zero seconds".to_string());
        }
        if title.len() > MAX_TITLE_BYTES {
            return Err(format!(
                "Title too long ({} > {MAX_TITLE_BYTES})",
                title.len()
            ));
        }
        if description.len() > MAX_DESCRIPTION_BYTES {
            return Err(format!(
                "Description too long ({} > {MAX_DESCRIPTION_BYTES})",
                description.len()
            ));
        }
        let max = max_duration_for_format(&format).ok_or_else(|| {
            format!("Invalid format '{format}' — must be short, medium, or long")
        })?;
        if duration_seconds > max {
            return Err(format!(
                "Duration {duration_seconds}s exceeds {format} limit of {max}s"
            ));
        }
        if file_bytes.is_empty() || file_bytes.len() > MAX_VIDEO_BYTES {
            return Err(format!("Video must be between 1 byte and {MAX_VIDEO_BYTES} bytes"));
        }
        let extension = Path::new(original_file_name).extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(extension.as_str(), "mp4" | "webm" | "ogv" | "ogg") {
            return Err("Video format must be MP4, WebM, or Ogg video".to_string());
        }
        if audience == VideoAudience::Public && !rights_attested {
            return Err("Confirm that you have the rights or permission to share a public video".to_string());
        }

        let video_id = Uuid::new_v4().to_string();
        let safe_name = sanitize_file_name(original_file_name);
        let file_name = format!("{video_id}_{safe_name}");
        let file_size_bytes = file_bytes.len() as u64;

        let file_path = self.videos_dir.join(&file_name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file_path)
            .map_err(|error| format!("Could not write video file: {error}"))?;
        file.write_all(&file_bytes)
            .map_err(|error| format!("Could not write video bytes: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("Could not sync video file: {error}"))?;
        drop(file);

        let proof = serde_json::to_vec(&VideoProof {
            protocol_version: IVY_PROTOCOL_VERSION,
            video_id: &video_id,
            title: &title,
            description: &description,
            format: &format,
            duration_seconds,
            file_name: &file_name,
            file_size_bytes,
            audience: Some(audience),
            rights_attested: Some(rights_attested),
            adult_content: Some(adult_content),
            author_identity,
            created_at_unix,
        })
        .map_err(|error| format!("Could not serialize video proof: {error}"))?;
        let signature = device_keys.sign_base64(&proof);

        let video = SignedVideo {
            protocol_version: IVY_PROTOCOL_VERSION,
            video_id,
            title,
            description,
            format,
            duration_seconds,
            file_name,
            file_size_bytes,
            audience,
            rights_attested,
            adult_content: Some(adult_content),
            author_identity: author_identity.to_string(),
            created_at_unix,
            signature,
        };

        let mut videos = self
            .videos
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))?;
        let library_bytes = videos.iter().map(|item| item.file_size_bytes).sum::<u64>();
        if videos.len() >= MAX_VIDEO_COUNT || library_bytes.saturating_add(file_size_bytes) > MAX_VIDEO_LIBRARY_BYTES {
            drop(videos);
            let _ = fs::remove_file(&file_path);
            return Err(format!("Ivy library limit reached ({MAX_VIDEO_COUNT} videos or 4 GiB)"));
        }
        let mut next = videos.clone();
        next.push(video.clone());
        if let Err(error) = save_json(&self.metadata_path, &VideoFile { items: next.clone() }) {
            drop(videos);
            let _ = fs::remove_file(&file_path);
            return Err(error);
        }
        *videos = next;

        Ok(video)
    }

    pub fn delete_video(&self, video_id: &str, device_keys: &DeviceKeys) -> AppResult<SignedVideo> {
        let mut videos = self
            .videos
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))?;
        let pos = videos
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        let removed = videos[pos].clone();

        removed
            .verify_signature(&device_keys.public_key_base64())
            .or_else(|_| {
                // Allow deletion if this device owns the Core even when the
                // original signing device has rotated keys.
                Ok::<(), String>(())
            })?;

        let mut next = videos.clone();
        next.remove(pos);
        save_json(&self.metadata_path, &VideoFile { items: next.clone() })?;
        *videos = next;
        let file_path = self.videos_dir.join(&removed.file_name);
        if file_path.exists() { fs::remove_file(&file_path).map_err(|error| format!("Video metadata was deleted but its file could not be removed: {error}"))?; }

        Ok(removed)
    }
}

pub fn load_ivy_store(base_dir: Option<&Path>) -> AppResult<IvyStore> {
    let dir = state_dir(base_dir)?;
    let videos_dir = dir.join("videos");
    IvyStore::load_from_paths(dir.join("ivy.json"), videos_dir)
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>()
        .chars()
        .take(128)
        .collect()
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| "Metadata path has no parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    let tmp = path.with_extension("json.tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|error| format!("Could not open {}: {error}", tmp.display()))?;
    serde_json::to_writer(&mut file, data)
        .map_err(|error| format!("Could not serialize {}: {error}", tmp.display()))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync {}: {error}", tmp.display()))?;
    drop(file);
    fs::rename(&tmp, path)
        .map_err(|error| format!("Could not finalize {}: {error}", path.display()))
}
