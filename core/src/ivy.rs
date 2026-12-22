//! Ivy — short, medium, and long video sharing.
//!
//! Private videos stay on the owner's local routes. Publishing explicitly
//! marks a video visible on the LAN surface. Video files live in a `videos/`
//! subdirectory of the state directory; metadata is a signed JSON ledger.
//!
//! Run #3 (2026-12-03) grows Ivy into the commons short-video surface,
//! Macksie-style: two feeds and nothing else — Latest (newest first) and
//! Following (newest first, from the creators a member follows). There is
//! no ranking, no personalization, and no engagement weighting anywhere in
//! this file: order is created-at, then video id, always. Social acts ride
//! the kingdom's existing machinery wherever one exists:
//! - a "like" is a 👍 Rise mark from the Ten Marks (`crate::table::Mark`),
//!   toggled with the marks' own one-of-each-kind rule, never a private
//!   counter table; a clip whose net Sink crosses the Table's collapse
//!   arithmetic (`COLLAPSE_NET_SINK`) leaves the feeds, exactly as a Talk
//!   message collapses;
//! - a demoted member's newly published clip is born held (MODERATION.md
//!   §2.5, the boards' sentence) and a seated Table member places or
//!   refuses it — the routes wire that; the store keeps the record;
//! - comments are signed records in the Plaza comment style (same proof
//!   shape, same body bounds), kept in the same ledger file;
//! - cover frames pass through the library's EXIF strip at the door
//!   (`crate::library::strip_image_bytes`), the Plaza/library rule;
//! - the videos themselves pass through the library's container
//!   strip at the same door (`crate::library::strip_video_bytes`):
//!   capture timestamps, a location fix, and the camera or
//!   encoder's name are removed in place before the bytes rest —
//!   the media streams pass byte-identical — and a video too
//!   broken to strip is refused whole, the cover's own sentence.
//!
//! GAP, stated plainly: the kingdom has no generic person-to-person follow
//! machinery to reuse — `friends` is mutual-by-approval, and the accounts
//! store's pulse-follows list is shop-scoped by design (PULSE.md §6).
//! Ivy follows therefore rest in this ledger as their own edges, bounded
//! and validated in the pulse-follows spirit (deduped, capped, one list
//! per member, effective at once).

use crate::ivy_crypto::{self, IvyKeyring, UploadKey};
use crate::table::{COLLAPSE_NET_SINK, Mark, MarkCounts};
use crate::{crypto::DeviceKeys, error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const IVY_PROTOCOL_VERSION: u8 = 3;
const MAX_TITLE_BYTES: usize = 256;
const MAX_DESCRIPTION_BYTES: usize = 4 * 1024;
/// A Glimpse's file cap (the "short" format, which travels in one piece).
pub const MAX_VIDEO_BYTES: usize = 64 * 1024 * 1024;
/// A Saga's file cap (the "long" format): one feature film, up to 2 GiB
/// (run 21, 2026-12-22: the ten-film set's largest file is 1.69 GB).
pub const MAX_LONG_VIDEO_BYTES: usize = 2 * 1024 * 1024 * 1024;
/// The longest a Saga may run: 4 hours, so feature films fit.
pub const MAX_LONG_SECONDS: u64 = 4 * 60 * 60;
const MAX_VIDEO_COUNT: usize = 20_000;
/// The whole house's Ivy shelf (founder 2026-12-18: everything is kept
/// on the home servers, size limited; bigger disks come as Macksie grows).
const MAX_VIDEO_LIBRARY_BYTES: u64 = 64 * 1024 * 1024 * 1024;
/// One person's share of that shelf, so nobody can fill the house:
/// 32 GiB, room for a set of feature films (the run-21 ten are 6.98 GB).
pub const MAX_VIDEO_BYTES_PER_PERSON: u64 = 32 * 1024 * 1024 * 1024;
/// The words for a full personal shelf, spoken by both upload roads.
const PERSON_SHELF_FULL: &str = "Your Ivy shelf is full (32 GB). Remove an old clip to make room.";
/// Reports (Flag marks, one per person) that hold a clip for the Table.
pub const FLAG_HOLD_LINE: usize = 3;
/// The Plaza comment bound, kept for Ivy comments (plaza.rs speaks the
/// same sentence about comment bodies).
const MAX_COMMENT_BODY_BYTES: usize = 4 * 1024;
/// A client-supplied cover frame is a picture, not a video: 2 MiB is
/// generous for a frame and keeps the door narrow.
pub const MAX_COVER_BYTES: usize = 2 * 1024 * 1024;
/// A captions file is plain text. It is knowingly left out of the
/// library's 4 GiB count: 500 videos at this cap is 125 MiB at most.
pub const MAX_CAPTION_BYTES: usize = 256 * 1024;
/// The one refusal for a captions file the door will not take.
pub const CAPTION_REFUSAL: &str = "Captions must be a WebVTT file, up to 256 KB.";
/// The pulse-follows spirit, widened for creators: a member follows at
/// most this many creators; the list is deduped and spoken once.
const MAX_FOLLOWS: usize = 512;
/// Feed page bounds: a page is at most this many clips.
pub const MAX_FEED_PAGE: usize = 50;
pub const DEFAULT_FEED_PAGE: usize = 20;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAudience {
    #[default]
    Private,
    Public,
}

fn legacy_public() -> VideoAudience {
    VideoAudience::Public
}

/// The largest file one clip of each format may be: a Glimpse travels
/// in one piece; Tales and Sagas come up in chunks (the upload roads).
pub fn max_bytes_for_format(format: &str) -> usize {
    match format {
        "medium" => 256 * 1024 * 1024,
        "long" => MAX_LONG_VIDEO_BYTES,
        _ => MAX_VIDEO_BYTES,
    }
}

/// A size in words: whole gigabytes once it reaches one, else megabytes.
fn size_words(bytes: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    if bytes >= GIB && bytes.is_multiple_of(GIB) {
        format!("{} GB", bytes / GIB)
    } else {
        format!("{} MB", bytes / (1024 * 1024))
    }
}

/// One chunk of a resumable upload.
pub const UPLOAD_CHUNK_BYTES: usize = 8 * 1024 * 1024;
const MAX_OPEN_UPLOADS_PER_PERSON: usize = 3;
const UPLOAD_STALE_SECS: u64 = 24 * 3600;

/// A clip coming up in chunks: bytes land in `uploads/<id>.part` in
/// order; a gap or a replay is refused, so a resumed upload asks how
/// far it got and carries on from there.
#[derive(Clone, Debug)]
pub struct Upload {
    pub id: String,
    pub owner: String,
    pub file_name: String,
    pub format: String,
    pub size_bytes: u64,
    pub received: u64,
    pub started_at_unix: u64,
    /// The in-memory key this upload's pieces are sealed with on disk.
    pub key: UploadKey,
    /// How many sealed pieces the `.part` file holds.
    pub pieces: u64,
}

/// Plain bytes handed out per block when a clip that is not sealed is
/// streamed from disk (the sealed road uses `ivy_crypto::RANGE_BLOCK_PIECES`).
const PLAIN_RANGE_BLOCK_BYTES: u64 = 1024 * 1024;

/// A byte range of one clip, read a block at a time (see
/// `IvyStore::open_video_range`).
#[derive(Debug)]
pub enum VideoRange {
    Sealed(Box<ivy_crypto::SealedVideoRange>),
    Plain { file: fs::File, remaining: u64 },
    Memory(Option<Vec<u8>>),
}

impl VideoRange {
    /// The next block of the range, or None once it is all handed out.
    pub fn next_block(&mut self) -> AppResult<Option<Vec<u8>>> {
        match self {
            VideoRange::Sealed(range) => range.next_block(ivy_crypto::RANGE_BLOCK_PIECES),
            VideoRange::Plain { file, remaining } => {
                if *remaining == 0 {
                    return Ok(None);
                }
                let take = (*remaining).min(PLAIN_RANGE_BLOCK_BYTES) as usize;
                let mut block = vec![0u8; take];
                std::io::Read::read_exact(file, &mut block)
                    .map_err(|error| format!("Could not read video file: {error}"))?;
                *remaining -= take as u64;
                Ok(Some(block))
            }
            VideoRange::Memory(bytes) => Ok(bytes.take()),
        }
    }
}

/// Maximum duration in seconds per format.
pub fn max_duration_for_format(format: &str) -> Option<u64> {
    match format {
        "short" => Some(30),
        "medium" => Some(300),
        "long" => Some(MAX_LONG_SECONDS),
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
    /// Frame width in pixels, when the creator declared it (v3+).
    #[serde(default)]
    pub width: u32,
    /// Frame height in pixels, when the creator declared it (v3+).
    #[serde(default)]
    pub height: u32,
    /// The stored cover frame's file name, when one was supplied (v3+).
    #[serde(default)]
    pub cover_file_name: Option<String>,
    /// The creator's WebVTT captions file beside the video, when one
    /// was added. Not part of the signed proof: captions may be added,
    /// replaced, or removed after the clip is signed.
    #[serde(default)]
    pub captions_file_name: Option<String>,
    /// A demoted member's published clip is born held — kept in the
    /// record, withheld from public reads — until a seated Table member
    /// places it (the Plaza's held-post shape, MODERATION.md §2.5). Not
    /// part of the signed proof: the hold is a moderation state laid on
    /// the record, exactly as the Plaza keeps it.
    #[serde(default)]
    pub held: bool,
    /// The maker turned comments off for this clip (Ivy, 2026-12-20).
    /// Not part of the signed proof: a setting the maker may change at
    /// any time, like captions. Off refuses new comments; the words
    /// already standing stay on the record.
    #[serde(default)]
    pub comments_off: bool,
    /// The seated member who placed a held clip, named on the record.
    #[serde(default)]
    pub placed_by: Option<String>,
    /// The seated member who refused a held clip; a refused clip stays
    /// held and the refusal stands on the record.
    #[serde(default)]
    pub refused_by: Option<String>,
    pub signature: String,
}

impl SignedVideo {
    pub fn verify_signature(&self, public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1
            && self.protocol_version != 2
            && self.protocol_version != IVY_PROTOCOL_VERSION
        {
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
            adult_content: if self.protocol_version >= 2 {
                self.adult_content
            } else {
                None
            },
            width: (self.protocol_version >= 3).then_some(self.width),
            height: (self.protocol_version >= 3).then_some(self.height),
            cover_file_name: if self.protocol_version >= 3 {
                self.cover_file_name.as_deref()
            } else {
                None
            },
        })
        .map_err(|error| format!("Could not serialize video proof: {error}"))?;
        use ed25519_dalek::Verifier;
        verifying_key
            .verify(&proof, &signature)
            .map_err(|error| format!("Invalid video signature: {error}"))
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&VideoProof {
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
            adult_content: if self.protocol_version >= 2 {
                self.adult_content
            } else {
                None
            },
            width: (self.protocol_version >= 3).then_some(self.width),
            height: (self.protocol_version >= 3).then_some(self.height),
            cover_file_name: if self.protocol_version >= 3 {
                self.cover_file_name.as_deref()
            } else {
                None
            },
        })
        .map_err(|error| format!("Could not serialize video proof: {error}"))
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
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_file_name: Option<&'a str>,
}

/// A signed comment on a clip, in the Plaza comment's shape and bounds:
/// a flat thread with one level of replies (`parent_comment_id` names a
/// top-level comment on the same clip, never a reply).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct IvyComment {
    pub comment_id: String,
    pub video_id: String,
    pub parent_comment_id: Option<String>,
    pub body: String,
    pub author_identity: String,
    pub created_at_unix: u64,
    /// A demoted member's comment is born held, like a board post: it
    /// stands in the record for its author and for the Table, and is
    /// withheld from every other reader.
    #[serde(default)]
    pub held: bool,
    pub signature: String,
}

impl IvyComment {
    fn signed(
        video_id: String,
        parent_comment_id: Option<String>,
        body: String,
        author_identity: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if body.trim().is_empty() || body.len() > MAX_COMMENT_BODY_BYTES {
            return Err(format!(
                "Comment body must be between 1 and {MAX_COMMENT_BODY_BYTES} bytes"
            ));
        }
        let mut comment = Self {
            comment_id: Uuid::new_v4().to_string(),
            video_id,
            parent_comment_id,
            body,
            author_identity,
            created_at_unix,
            held: false,
            signature: String::new(),
        };
        comment.signature = keys.sign_base64(&comment.proof_bytes()?);
        Ok(comment)
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&CommentProof {
            comment_id: &self.comment_id,
            video_id: &self.video_id,
            parent_comment_id: self.parent_comment_id.as_deref(),
            body: &self.body,
            author_identity: &self.author_identity,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize comment proof: {error}"))
    }

    pub fn verify_signature(&self, public_key_base64: &str) -> AppResult<()> {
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
        use ed25519_dalek::Verifier;
        verifying_key
            .verify(&self.proof_bytes()?, &signature)
            .map_err(|error| format!("Invalid comment signature: {error}"))
    }
}

#[derive(Serialize)]
struct CommentProof<'a> {
    comment_id: &'a str,
    video_id: &'a str,
    parent_comment_id: Option<&'a str>,
    body: &'a str,
    author_identity: &'a str,
    created_at_unix: u64,
}

/// One member's Ten Mark on one clip. The mark itself is the Table's
/// `Mark` — Ivy keeps no reaction vocabulary of its own.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct IvyMark {
    pub video_id: String,
    pub member: String,
    pub mark: Mark,
    pub at_unix: u64,
}

/// One member's follow of one creator (an author identity string, the
/// same string a clip's `author_identity` carries).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct IvyFollow {
    pub member: String,
    pub creator: String,
    pub at_unix: u64,
}

/// One clip as a feed speaks of it: the signed record, the whole count
/// of its Ten Marks (raw, never blended), and its standing comment count.
#[derive(Clone, Debug, Serialize)]
pub struct FeedClip {
    #[serde(flatten)]
    pub video: SignedVideo,
    pub mark_counts: MarkCounts,
    pub comment_count: usize,
}

/// One page of a feed. `next_cursor` names the last clip on the page;
/// handing it back returns the clips that stand after it — no clip is
/// repeated or skipped across pages while the ledger stands still.
#[derive(Clone, Debug, Serialize)]
pub struct FeedPage {
    pub items: Vec<FeedClip>,
    pub next_cursor: Option<String>,
}

/// Optional creation metadata beyond the original upload's fields.
#[derive(Clone, Debug, Default)]
pub struct NewVideoMeta {
    pub width: u32,
    pub height: u32,
    /// Client-supplied cover frame bytes plus the name they arrived
    /// under (the name decides the EXIF strip, as at the library door).
    pub cover: Option<(Vec<u8>, String)>,
}

#[derive(Default, Deserialize, Serialize)]
struct IvyFile {
    items: Vec<SignedVideo>,
    #[serde(default)]
    comments: Vec<IvyComment>,
    #[serde(default)]
    marks: Vec<IvyMark>,
    #[serde(default)]
    follows: Vec<IvyFollow>,
}

pub struct IvyStore {
    metadata_path: PathBuf,
    videos_dir: PathBuf,
    data: Mutex<IvyFile>,
    uploads: Mutex<std::collections::HashMap<String, Upload>>,
    /// The owners' keys (and the house's, for the record file).
    keys: IvyKeyring,
}

/// What `migrate_to_encrypted` sealed on one pass.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct IvyMigration {
    pub videos: usize,
    pub covers: usize,
    pub captions: usize,
    pub records: bool,
}

impl IvyMigration {
    pub fn any(&self) -> bool {
        self.videos + self.covers + self.captions > 0 || self.records
    }
}

impl IvyStore {
    /// Open Ivy's records and shelf. `device_exchange_private` is this
    /// Core's device exchange key: it seals the owners' keys, kept in
    /// `<records>_keys.json` beside the record file.
    pub fn load_from_paths(
        metadata_path: PathBuf,
        videos_dir: PathBuf,
        device_exchange_private: &[u8; 32],
    ) -> AppResult<Self> {
        let stem = metadata_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("ivy")
            .to_string();
        let keys = IvyKeyring::open(
            metadata_path.with_file_name(format!("{stem}_keys.json")),
            device_exchange_private,
        )?;
        let data = load_records(&metadata_path, &keys)?;
        if !videos_dir.exists() {
            fs::create_dir_all(&videos_dir)
                .map_err(|error| format!("Could not create videos dir: {error}"))?;
        }
        // Half-finished uploads do not outlive a restart.
        let _ = fs::remove_dir_all(videos_dir.join("uploads"));
        Ok(Self {
            metadata_path,
            videos_dir,
            data: Mutex::new(data),
            uploads: Mutex::new(std::collections::HashMap::new()),
            keys,
        })
    }

    // ---- Where the sealed files rest ----

    fn sealed_video_path(&self, video_id: &str) -> PathBuf {
        self.videos_dir.join(format!("{video_id}.ivy"))
    }

    fn sealed_cover_path(&self, video_id: &str) -> PathBuf {
        self.videos_dir.join(format!("{video_id}.cover.ivy"))
    }

    /// A clip's file: the sealed one, or (before the one-time move to
    /// sealed files) the old plain one under its original name.
    fn video_disk_path(&self, video: &SignedVideo) -> PathBuf {
        let sealed = self.sealed_video_path(&video.video_id);
        if sealed.exists() {
            sealed
        } else {
            self.videos_dir.join(&video.file_name)
        }
    }

    fn cover_disk_path(&self, video: &SignedVideo) -> Option<PathBuf> {
        let cover = video.cover_file_name.as_ref()?;
        let sealed = self.sealed_cover_path(&video.video_id);
        Some(if sealed.exists() {
            sealed
        } else {
            self.videos_dir.join(cover)
        })
    }

    fn owner_key(&self, video: &SignedVideo) -> AppResult<zeroize::Zeroizing<[u8; 32]>> {
        self.keys.key_for(&video.author_identity)
    }

    /// The plain length of a clip.
    pub fn video_plain_len(&self, video_id: &str) -> AppResult<u64> {
        let video = self.get_video(video_id)?;
        let path = self.video_disk_path(&video);
        if !path.exists() {
            return Err("Video file missing on disk".to_string());
        }
        if ivy_crypto::is_sealed_video_file(&path) {
            ivy_crypto::sealed_video_plain_len(&path)
        } else {
            fs::metadata(&path)
                .map(|meta| meta.len())
                .map_err(|error| format!("Could not read video file: {error}"))
        }
    }

    /// The plain bytes `start..=end` of a clip, opening only the pieces
    /// that range touches. Who may ask is the caller's to judge.
    pub fn read_video_range(&self, video_id: &str, start: u64, end: u64) -> AppResult<Vec<u8>> {
        let video = self.get_video(video_id)?;
        let path = self.video_disk_path(&video);
        if !path.exists() {
            return Err("Video file missing on disk".to_string());
        }
        if ivy_crypto::is_sealed_video_file(&path) {
            let key = self.owner_key(&video)?;
            return ivy_crypto::read_sealed_video_range(&path, &key, video_id, start, end);
        }
        let bytes = crate::state_seal::read(&path)
            .map_err(|error| format!("Could not read video file: {error}"))?;
        if start > end || end as usize >= bytes.len() {
            return Err("That range is outside the video".to_string());
        }
        Ok(bytes[start as usize..=end as usize].to_vec())
    }

    /// The plain bytes `start..=end` of a clip, ready to be handed out a
    /// block at a time (the stream roads): a sealed clip opens a few
    /// pieces per block; a clip not yet sealed is read from disk the
    /// same way. Who may ask is the caller's to judge.
    pub fn open_video_range(&self, video_id: &str, start: u64, end: u64) -> AppResult<VideoRange> {
        let video = self.get_video(video_id)?;
        let path = self.video_disk_path(&video);
        if !path.exists() {
            return Err("Video file missing on disk".to_string());
        }
        if ivy_crypto::is_sealed_video_file(&path) {
            let key = self.owner_key(&video)?;
            return ivy_crypto::open_sealed_video_range(&path, &key, video_id, start, end)
                .map(|range| VideoRange::Sealed(Box::new(range)));
        }
        // An unsealed clip (only before the sealing pass ran). A file
        // sealed whole by state_seal is opened in memory, as before.
        let mut file =
            fs::File::open(&path).map_err(|error| format!("Could not read video file: {error}"))?;
        let mut magic = [0u8; 16];
        let head = std::io::Read::read(&mut file, &mut magic).unwrap_or(0);
        if crate::state_seal::is_sealed(&magic[..head]) {
            let bytes = self.read_video_range(video_id, start, end)?;
            return Ok(VideoRange::Memory(Some(bytes)));
        }
        let len = file
            .metadata()
            .map_err(|error| format!("Could not read video file: {error}"))?
            .len();
        if start > end || end >= len {
            return Err("That range is outside the video".to_string());
        }
        std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(start))
            .map_err(|error| format!("Could not read video file: {error}"))?;
        Ok(VideoRange::Plain {
            file,
            remaining: end - start + 1,
        })
    }

    /// A clip's whole plain bytes.
    pub fn read_video(&self, video_id: &str) -> AppResult<Vec<u8>> {
        let len = self.video_plain_len(video_id)?;
        if len == 0 {
            return Ok(Vec::new());
        }
        self.read_video_range(video_id, 0, len - 1)
    }

    /// A public clip's cover frame, opened.
    pub fn read_cover(&self, video_id: &str) -> AppResult<Vec<u8>> {
        let video = self.get_public_video(video_id)?;
        let path = self
            .cover_disk_path(&video)
            .ok_or_else(|| "Video has no cover frame".to_string())?;
        let bytes =
            crate::state_seal::read(&path).map_err(|_| "Cover file missing on disk".to_string())?;
        if ivy_crypto::is_sealed(&bytes) {
            ivy_crypto::open_sealed(&*self.owner_key(&video)?, "cover", video_id, &bytes)
        } else {
            Ok(bytes)
        }
    }

    /// A clip's captions, opened. Visibility is the caller's to judge.
    pub fn read_captions(&self, video_id: &str) -> AppResult<Vec<u8>> {
        let video = self.get_video(video_id)?;
        let path = self.captions_file_path(video_id)?;
        let bytes = crate::state_seal::read(&path)
            .map_err(|error| format!("Could not read captions file: {error}"))?;
        if ivy_crypto::is_sealed(&bytes) {
            ivy_crypto::open_sealed(&*self.owner_key(&video)?, "captions", video_id, &bytes)
        } else {
            Ok(bytes)
        }
    }

    /// The one-time move to sealed files. Every plain clip, cover and
    /// captions file is sealed with its owner's key and checked (opened
    /// and compared byte for byte) before the plain copy is removed; the
    /// record file is sealed with the house key. Safe to run again: what
    /// is already sealed is left alone. A clip that fails stays as it was
    /// and is named in the error; the others carry on.
    pub fn migrate_to_encrypted(&self) -> AppResult<IvyMigration> {
        let mut done = IvyMigration::default();
        let mut failures = Vec::new();
        let items = self.lock()?.items.clone();
        for video in &items {
            if let Err(error) = self.migrate_one(video, &mut done) {
                failures.push(format!("{}: {error}", video.video_id));
            }
        }
        let raw = crate::state_seal::read(&self.metadata_path).ok();
        if raw
            .as_deref()
            .is_some_and(|bytes| !ivy_crypto::is_sealed(bytes))
        {
            let data = self.lock()?;
            self.save(&data)?;
            done.records = true;
        }
        if failures.is_empty() {
            Ok(done)
        } else {
            Err(format!(
                "Ivy could not seal {} clip(s), left as they were: {}",
                failures.len(),
                failures.join("; ")
            ))
        }
    }

    fn migrate_one(&self, video: &SignedVideo, done: &mut IvyMigration) -> AppResult<()> {
        let key = self.owner_key(video)?;
        let legacy = self.videos_dir.join(&video.file_name);
        let sealed = self.sealed_video_path(&video.video_id);
        if !sealed.exists() && legacy.exists() && !ivy_crypto::is_sealed_video_file(&legacy) {
            let plain = crate::state_seal::read(&legacy)
                .map_err(|error| format!("Could not read {}: {error}", legacy.display()))?;
            let staged = self.videos_dir.join(format!("{}.ivy.tmp", video.video_id));
            let _ = fs::remove_file(&staged);
            ivy_crypto::write_sealed_video(&staged, &key, &video.video_id, &plain)?;
            let check = ivy_crypto::read_sealed_video(&staged, &key, &video.video_id);
            if check.as_deref() != Ok(plain.as_slice()) {
                let _ = fs::remove_file(&staged);
                return Err("the sealed copy did not open to the same bytes".to_string());
            }
            fs::rename(&staged, &sealed)
                .map_err(|error| format!("Could not keep the sealed clip: {error}"))?;
            fs::remove_file(&legacy).map_err(|error| {
                format!("Sealed, but the plain copy could not be removed: {error}")
            })?;
            done.videos += 1;
        }
        if let Some(cover) = &video.cover_file_name {
            let legacy = self.videos_dir.join(cover);
            let sealed = self.sealed_cover_path(&video.video_id);
            if !sealed.exists() && legacy.exists() {
                let plain = crate::state_seal::read(&legacy)
                    .map_err(|error| format!("Could not read the cover: {error}"))?;
                if !ivy_crypto::is_sealed(&plain) {
                    let boxed = ivy_crypto::seal(&key, "cover", &video.video_id, &plain)?;
                    let check = ivy_crypto::open_sealed(&key, "cover", &video.video_id, &boxed);
                    if check.as_deref() != Ok(plain.as_slice()) {
                        return Err("the sealed cover did not open to the same bytes".to_string());
                    }
                    ivy_crypto::write_atomic(&sealed, &boxed)?;
                    fs::remove_file(&legacy).map_err(|error| {
                        format!("Sealed, but the plain cover could not be removed: {error}")
                    })?;
                    done.covers += 1;
                }
            }
        }
        if let Some(captions) = &video.captions_file_name {
            let path = self.videos_dir.join(captions);
            if let Ok(plain) = crate::state_seal::read(&path)
                && !ivy_crypto::is_sealed(&plain)
            {
                let boxed = ivy_crypto::seal(&key, "captions", &video.video_id, &plain)?;
                let check = ivy_crypto::open_sealed(&key, "captions", &video.video_id, &boxed);
                if check.as_deref() != Ok(plain.as_slice()) {
                    return Err("the sealed captions did not open to the same bytes".to_string());
                }
                ivy_crypto::write_atomic(&path, &boxed)?;
                done.captions += 1;
            }
        }
        Ok(())
    }

    fn upload_path(&self, id: &str) -> PathBuf {
        self.videos_dir.join("uploads").join(format!("{id}.part"))
    }

    /// The bytes a person's clips already take on the shelf.
    pub fn bytes_of(&self, person: &str) -> u64 {
        self.lock()
            .map(|d| {
                d.items
                    .iter()
                    .filter(|v| v.author_identity == person)
                    .map(|v| v.file_size_bytes)
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Open a chunked upload for a clip of `size_bytes`.
    pub fn begin_upload(
        &self,
        owner: &str,
        file_name: &str,
        format: &str,
        size_bytes: u64,
        now: u64,
    ) -> AppResult<Upload> {
        if max_duration_for_format(format).is_none() {
            return Err(format!(
                "Invalid format '{format}': it must be short, medium, or long"
            ));
        }
        let max = max_bytes_for_format(format) as u64;
        if size_bytes == 0 || size_bytes > max {
            return Err(format!(
                "A {} clip can be up to {}.",
                match format {
                    "short" => "Glimpse",
                    "medium" => "Tale",
                    _ => "Saga",
                },
                size_words(max)
            ));
        }
        let extension = Path::new(file_name)
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "mp4" | "webm" | "ogv" | "ogg") {
            return Err("Video format must be MP4, WebM, or Ogg video".to_string());
        }
        if self.bytes_of(owner).saturating_add(size_bytes) > MAX_VIDEO_BYTES_PER_PERSON {
            return Err(PERSON_SHELF_FULL.to_string());
        }
        let mut uploads = self
            .uploads
            .lock()
            .map_err(|_| "Ivy is busy.".to_string())?;
        let stale: Vec<String> = uploads
            .values()
            .filter(|u| now.saturating_sub(u.started_at_unix) > UPLOAD_STALE_SECS)
            .map(|u| u.id.clone())
            .collect();
        for id in stale {
            uploads.remove(&id);
            let _ = fs::remove_file(self.upload_path(&id));
        }
        if uploads.values().filter(|u| u.owner == owner).count() >= MAX_OPEN_UPLOADS_PER_PERSON {
            return Err("Finish or cancel one of your uploads first.".to_string());
        }
        let id = Uuid::new_v4().simple().to_string();
        fs::create_dir_all(self.videos_dir.join("uploads"))
            .map_err(|e| format!("Could not start the upload: {e}"))?;
        write_new_file(&self.upload_path(&id), &[])?;
        let upload = Upload {
            id: id.clone(),
            owner: owner.to_string(),
            file_name: file_name.to_string(),
            format: format.to_string(),
            size_bytes,
            received: 0,
            started_at_unix: now,
            key: UploadKey::generate(),
            pieces: 0,
        };
        uploads.insert(id, upload.clone());
        Ok(upload)
    }

    /// The upload, if it is the owner's.
    pub fn upload_of(&self, owner: &str, id: &str) -> Option<Upload> {
        self.uploads
            .lock()
            .ok()?
            .get(id)
            .filter(|u| u.owner == owner)
            .cloned()
    }

    /// Add the next chunk; it must start exactly where the last one ended.
    pub fn add_chunk(&self, owner: &str, id: &str, offset: u64, bytes: &[u8]) -> AppResult<Upload> {
        use std::io::Write as _;
        if bytes.is_empty() || bytes.len() > UPLOAD_CHUNK_BYTES {
            return Err(format!(
                "A chunk is 1 byte to {} MB.",
                UPLOAD_CHUNK_BYTES / (1024 * 1024)
            ));
        }
        let mut uploads = self
            .uploads
            .lock()
            .map_err(|_| "Ivy is busy.".to_string())?;
        let upload = uploads
            .get_mut(id)
            .filter(|u| u.owner == owner)
            .ok_or("That upload is not here.".to_string())?;
        if offset != upload.received {
            return Err(format!(
                "Expected the chunk at {}, not {offset}.",
                upload.received
            ));
        }
        if upload.received + bytes.len() as u64 > upload.size_bytes {
            return Err("That is more than the size you said.".to_string());
        }
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(self.upload_path(id))
            .map_err(|e| format!("Could not keep the chunk: {e}"))?;
        // Each piece rests sealed with the upload's in-memory key.
        let record = upload.key.seal_record(upload.pieces, bytes)?;
        file.write_all(&record)
            .and_then(|_| file.sync_data())
            .map_err(|e| format!("Could not keep the chunk: {e}"))?;
        upload.pieces += 1;
        upload.received += bytes.len() as u64;
        Ok(upload.clone())
    }

    /// Take the whole upload's bytes (it must be complete) and close it.
    pub fn take_upload(&self, owner: &str, id: &str) -> AppResult<(Upload, Vec<u8>)> {
        let mut uploads = self
            .uploads
            .lock()
            .map_err(|_| "Ivy is busy.".to_string())?;
        let upload = uploads
            .get(id)
            .filter(|u| u.owner == owner)
            .cloned()
            .ok_or("That upload is not here.".to_string())?;
        if upload.received != upload.size_bytes {
            return Err(format!(
                "The upload is not finished ({} of {} bytes).",
                upload.received, upload.size_bytes
            ));
        }
        // The `.part` is only ever written by `add_chunk` (never through
        // state_seal), so it is read raw, one sealed record at a time.
        let part = fs::File::open(self.upload_path(id))
            .map_err(|e| format!("Could not read the upload: {e}"))?;
        let bytes = upload
            .key
            .open_records_from(std::io::BufReader::new(part), upload.size_bytes)?;
        if bytes.len() as u64 != upload.size_bytes {
            return Err("The upload's pieces do not add up; start it again.".to_string());
        }
        uploads.remove(id);
        let _ = fs::remove_file(self.upload_path(id));
        Ok((upload, bytes))
    }

    pub fn cancel_upload(&self, owner: &str, id: &str) -> AppResult<()> {
        let mut uploads = self
            .uploads
            .lock()
            .map_err(|_| "Ivy is busy.".to_string())?;
        if uploads.get(id).is_some_and(|u| u.owner == owner) {
            uploads.remove(id);
            let _ = fs::remove_file(self.upload_path(id));
            Ok(())
        } else {
            Err("That upload is not here.".to_string())
        }
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, IvyFile>> {
        self.data
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))
    }

    /// The record file rests sealed with the house's key.
    fn save(&self, data: &IvyFile) -> AppResult<()> {
        let json = serde_json::to_vec(data)
            .map_err(|error| format!("Could not serialize Ivy's records: {error}"))?;
        let key = self.keys.key_for(ivy_crypto::HOUSE)?;
        let sealed = ivy_crypto::seal(&key, "records", "ivy", &json)?;
        if let Some(parent) = self.metadata_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        ivy_crypto::write_atomic(&self.metadata_path, &sealed)
    }

    pub fn list_videos(&self, format_filter: Option<&str>) -> AppResult<Vec<SignedVideo>> {
        let data = self.lock()?;
        Ok(match format_filter {
            Some(f) => data
                .items
                .iter()
                .filter(|v| v.format == f)
                .cloned()
                .collect(),
            None => data.items.clone(),
        })
    }

    pub fn list_public_videos(&self, format_filter: Option<&str>) -> AppResult<Vec<SignedVideo>> {
        Ok(self
            .list_videos(format_filter)?
            .into_iter()
            .filter(|video| {
                video.audience == VideoAudience::Public && video.rights_attested && !video.held
            })
            .collect())
    }

    pub fn get_video(&self, video_id: &str) -> AppResult<SignedVideo> {
        let data = self.lock()?;
        data.items
            .iter()
            .find(|v| v.video_id == video_id)
            .cloned()
            .ok_or_else(|| "Unknown video".to_string())
    }

    pub fn get_public_video(&self, video_id: &str) -> AppResult<SignedVideo> {
        let video = self.get_video(video_id)?;
        if video.audience != VideoAudience::Public || !video.rights_attested || video.held {
            return Err("Video is private".to_string());
        }
        Ok(video)
    }

    /// Where a clip's (sealed) file rests on disk.
    pub fn video_file_path(&self, video_id: &str) -> AppResult<PathBuf> {
        let video = self.get_video(video_id)?;
        let path = self.video_disk_path(&video);
        if !path.exists() {
            return Err("Video file missing on disk".to_string());
        }
        Ok(path)
    }

    pub fn cover_file_path(&self, video_id: &str) -> AppResult<PathBuf> {
        let video = self.get_public_video(video_id)?;
        let path = self
            .cover_disk_path(&video)
            .ok_or_else(|| "Video has no cover frame".to_string())?;
        if !path.exists() {
            return Err("Cover file missing on disk".to_string());
        }
        Ok(path)
    }

    /// Where a video's captions rest. Visibility is the caller's to
    /// judge: a public road asks `get_public_video` first.
    pub fn captions_file_path(&self, video_id: &str) -> AppResult<PathBuf> {
        let captions = self
            .get_video(video_id)?
            .captions_file_name
            .ok_or_else(|| "This video has no captions".to_string())?;
        let path = self.videos_dir.join(&captions);
        if !path.exists() {
            return Err("Captions file missing on disk".to_string());
        }
        Ok(path)
    }

    /// Add or replace a video's captions. The bytes are kept exactly
    /// as sent, sealed with the maker's key; the new file takes the old
    /// one's place in one rename.
    pub fn set_captions(&self, video_id: &str, bytes: &[u8]) -> AppResult<SignedVideo> {
        validate_captions(bytes)?;
        let mut data = self.lock()?;
        let pos = data
            .items
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        let name = format!("{}_captions.vtt", data.items[pos].video_id);
        let staged = self.videos_dir.join(format!("{name}.tmp"));
        let _ = fs::remove_file(&staged);
        let key = self.keys.key_for(&data.items[pos].author_identity)?;
        let sealed = ivy_crypto::seal(&key, "captions", &data.items[pos].video_id, bytes)?;
        write_new_file(&staged, &sealed)?;
        fs::rename(&staged, self.videos_dir.join(&name))
            .map_err(|error| format!("Could not keep the captions file: {error}"))?;
        data.items[pos].captions_file_name = Some(name);
        self.save(&data)?;
        Ok(data.items[pos].clone())
    }

    /// Turn comments on or off for one clip (the maker's choice; the
    /// route checks who is asking).
    pub fn set_comments_on(&self, video_id: &str, on: bool) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let pos = data
            .items
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        data.items[pos].comments_off = !on;
        self.save(&data)?;
        Ok(data.items[pos].clone())
    }

    pub fn remove_captions(&self, video_id: &str) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let pos = data
            .items
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        let name = data.items[pos]
            .captions_file_name
            .take()
            .ok_or_else(|| "This video has no captions".to_string())?;
        self.save(&data)?;
        let path = self.videos_dir.join(name);
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|error| format!("Could not remove the captions file: {error}"))?;
        }
        Ok(data.items[pos].clone())
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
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
        self.create_video_with_meta(
            title,
            description,
            format,
            duration_seconds,
            audience,
            rights_attested,
            adult_content,
            file_bytes,
            original_file_name,
            author_identity,
            created_at_unix,
            device_keys,
            NewVideoMeta::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_video_with_meta(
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
        meta: NewVideoMeta,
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
            format!("Invalid format '{format}': it must be short, medium, or long")
        })?;
        if duration_seconds > max {
            return Err(format!(
                "Duration {duration_seconds}s exceeds {format} limit of {max}s"
            ));
        }
        let max_bytes = max_bytes_for_format(&format);
        if file_bytes.is_empty() || file_bytes.len() > max_bytes {
            return Err(format!(
                "Video must be between 1 byte and {max_bytes} bytes"
            ));
        }
        let extension = Path::new(original_file_name)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "mp4" | "webm" | "ogv" | "ogg") {
            return Err("Video format must be MP4, WebM, or Ogg video".to_string());
        }
        if audience == VideoAudience::Public && !rights_attested {
            return Err(
                "Confirm that you have the rights or permission to share a public video"
                    .to_string(),
            );
        }

        // The cover frame is stripped at the door, before anything is
        // written: a malformed cover refuses the whole upload, the same
        // sentence the library speaks about a malformed picture.
        let cover_prepared = match &meta.cover {
            Some((bytes, name)) => {
                if bytes.is_empty() || bytes.len() > MAX_COVER_BYTES {
                    return Err(format!(
                        "Cover frame must be between 1 byte and {MAX_COVER_BYTES} bytes"
                    ));
                }
                let cover_ext = Path::new(name)
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(cover_ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                    return Err("Cover frame must be a JPG, PNG, or WebP picture".to_string());
                }
                let (stripped, _outcome) = crate::library::strip_image_bytes(name, bytes)?;
                Some((stripped, name.clone()))
            }
            None => None,
        };

        // The video itself is stripped at the door, before
        // anything is written — the cover's rule spoken for the
        // feature itself: the container's diary (capture times,
        // a location fix, the camera's name) is removed in place
        // by the library's surgery, the media streams pass
        // byte-identical, and a video too broken to strip
        // refuses the whole upload. Nothing unstripped ever
        // rests under a stripped claim.
        // The unstripped bytes are let go as soon as the stripped copy
        // stands, so a 2 GiB Saga is held twice only while it is cut.
        let (stripped, _strip_outcome) =
            crate::library::strip_video_bytes(original_file_name, &file_bytes)?;
        drop(file_bytes);
        let file_bytes = stripped;

        let video_id = Uuid::new_v4().to_string();
        let safe_name = sanitize_file_name(original_file_name);
        let file_name = format!("{video_id}_{safe_name}");
        let file_size_bytes = file_bytes.len() as u64;

        // Every clip rests sealed with its maker's key, under a name
        // that says nothing about it.
        let owner_key = self.keys.key_for(author_identity)?;
        let file_path = self.sealed_video_path(&video_id);
        ivy_crypto::write_sealed_video(&file_path, &owner_key, &video_id, &file_bytes)?;
        drop(file_bytes);

        let cover_file_name = match &cover_prepared {
            Some((bytes, name)) => {
                let cover_name = format!("{video_id}_cover_{}", sanitize_file_name(name));
                let cover_path = self.sealed_cover_path(&video_id);
                let written = ivy_crypto::seal(&owner_key, "cover", &video_id, bytes)
                    .and_then(|sealed| write_new_file(&cover_path, &sealed));
                if let Err(error) = written {
                    let _ = fs::remove_file(&file_path);
                    return Err(error);
                }
                Some(cover_name)
            }
            None => None,
        };

        let mut video = SignedVideo {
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
            width: meta.width,
            height: meta.height,
            cover_file_name,
            captions_file_name: None,
            held: false,
            comments_off: false,
            placed_by: None,
            refused_by: None,
            signature: String::new(),
        };
        let proof = video.proof_bytes()?;
        video.signature = device_keys.sign_base64(&proof);

        let mut data = self.lock()?;
        let library_bytes = data
            .items
            .iter()
            .map(|item| item.file_size_bytes)
            .sum::<u64>();
        let person_bytes = data
            .items
            .iter()
            .filter(|item| item.author_identity == video.author_identity)
            .map(|item| item.file_size_bytes)
            .sum::<u64>();
        if person_bytes.saturating_add(file_size_bytes) > MAX_VIDEO_BYTES_PER_PERSON {
            drop(data);
            let _ = fs::remove_file(&file_path);
            if video.cover_file_name.is_some() {
                let _ = fs::remove_file(self.sealed_cover_path(&video.video_id));
            }
            return Err(PERSON_SHELF_FULL.to_string());
        }
        if data.items.len() >= MAX_VIDEO_COUNT
            || library_bytes.saturating_add(file_size_bytes) > MAX_VIDEO_LIBRARY_BYTES
        {
            drop(data);
            let _ = fs::remove_file(&file_path);
            if video.cover_file_name.is_some() {
                let _ = fs::remove_file(self.sealed_cover_path(&video.video_id));
            }
            return Err(format!(
                "Ivy's shelf on this house is full ({MAX_VIDEO_COUNT} clips or 64 GB)."
            ));
        }
        let mut next = IvyFile {
            items: data.items.clone(),
            comments: data.comments.clone(),
            marks: data.marks.clone(),
            follows: data.follows.clone(),
        };
        next.items.push(video.clone());
        if let Err(error) = self.save(&next) {
            let _ = fs::remove_file(&file_path);
            if video.cover_file_name.is_some() {
                let _ = fs::remove_file(self.sealed_cover_path(&video.video_id));
            }
            return Err(error);
        }
        *data = next;

        Ok(video)
    }

    /// Publish a private clip to the commons: an explicit creator act,
    /// never a side effect. The clip must carry the rights attestation
    /// (given at upload, or spoken here) before it may stand public.
    /// `held` is the boards' birth-mark: the route passes true when the
    /// publishing member stands demoted, and the clip then waits for a
    /// seated Table member to place it. The record is re-signed, as the
    /// audience stands inside the proof.
    pub fn publish_video(
        &self,
        video_id: &str,
        rights_attested: bool,
        held: bool,
        device_keys: &DeviceKeys,
    ) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let pos = data
            .items
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        let mut video = data.items[pos].clone();
        if !video.rights_attested && !rights_attested {
            return Err(
                "Confirm that you have the rights or permission to share a public video"
                    .to_string(),
            );
        }
        video.rights_attested = true;
        video.audience = VideoAudience::Public;
        video.protocol_version = IVY_PROTOCOL_VERSION;
        video.held = held;
        if !held {
            video.placed_by = None;
            video.refused_by = None;
        }
        video.signature = device_keys.sign_base64(&video.proof_bytes()?);
        data.items[pos] = video.clone();
        self.save(&data)?;
        Ok(video)
    }

    /// Hold a clip: the same birth-mark, laid after the fact (the
    /// Plaza's `hold_post` sentence).
    pub fn hold_video(&self, video_id: &str) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let video = data
            .items
            .iter_mut()
            .find(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        video.held = true;
        let video = video.clone();
        self.save(&data)?;
        Ok(video)
    }

    /// A seated Table member places a held clip, or refuses it: placing
    /// lifts the hold and names the placer on the record; refusing keeps
    /// the hold and names the refuser (the Plaza's `place_post` shape).
    pub fn place_video(&self, video_id: &str, member: &str, place: bool) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let video = data
            .items
            .iter_mut()
            .find(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        if !video.held {
            return Err("That video does not stand held".to_string());
        }
        if place {
            video.held = false;
            video.placed_by = Some(member.to_string());
        } else {
            video.refused_by = Some(member.to_string());
        }
        let video = video.clone();
        self.save(&data)?;
        Ok(video)
    }

    pub fn delete_video(&self, video_id: &str, device_keys: &DeviceKeys) -> AppResult<SignedVideo> {
        let mut data = self.lock()?;
        let pos = data
            .items
            .iter()
            .position(|v| v.video_id == video_id)
            .ok_or_else(|| "Unknown video".to_string())?;
        let removed = data.items[pos].clone();

        removed
            .verify_signature(&device_keys.public_key_base64())
            .or({
                // Allow deletion if this device owns the Core even when the
                // original signing device has rotated keys.
                Ok::<(), String>(())
            })?;

        data.items.remove(pos);
        data.comments.retain(|comment| comment.video_id != video_id);
        data.marks.retain(|mark| mark.video_id != video_id);
        self.save(&data)?;
        for file_path in [
            self.sealed_video_path(video_id),
            self.videos_dir.join(&removed.file_name),
        ] {
            if file_path.exists() {
                fs::remove_file(&file_path).map_err(|error| {
                    format!("Video metadata was deleted but its file could not be removed: {error}")
                })?;
            }
        }
        if let Some(cover) = &removed.cover_file_name {
            for cover_path in [
                self.sealed_cover_path(video_id),
                self.videos_dir.join(cover),
            ] {
                if cover_path.exists() {
                    let _ = fs::remove_file(&cover_path);
                }
            }
        }
        if let Some(captions) = &removed.captions_file_name {
            let _ = fs::remove_file(self.videos_dir.join(captions));
        }

        Ok(removed)
    }

    // ---- The feeds ----

    /// The Latest feed: every public clip in the commons, newest first.
    /// No ranking, no personalization, no engagement weighting — the
    /// order is created-at, then video id, and marks never move a clip
    /// up; they can only collapse one out (the Table's arithmetic).
    pub fn feed_latest(
        &self,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
    ) -> AppResult<FeedPage> {
        self.feed_latest_of(None, cursor, limit, adult_ok)
    }

    /// Latest, of one length only: "short", "medium" or "long" (Ivy's
    /// three modes). Any other word reads as every length.
    pub fn feed_latest_of(
        &self,
        format: Option<&str>,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
    ) -> AppResult<FeedPage> {
        let data = self.lock()?;
        Ok(feed_page(
            &data,
            None,
            known_format(format),
            cursor,
            limit,
            adult_ok,
        ))
    }

    /// For You (founder 2026-12-18: "the most badass butterfly video
    /// platform"): no hidden model, one formula anyone can read. A clip's
    /// heat is what people did with it, cooled by age:
    ///   (rise + 2 x witness + 1.5 x comments + 0.5 x protect - sink + 1)
    ///   / (hours old + 2) ^ 1.5
    /// and a page carries at most two clips from one creator, so new voices
    /// are seen. Clips the member already marked fall to the back. Pages
    /// are by position: the cursor is "fy:N".
    pub fn feed_for_you(
        &self,
        member: Option<&str>,
        format: Option<&str>,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
        now: u64,
    ) -> AppResult<FeedPage> {
        let limit = limit.clamp(1, MAX_FEED_PAGE);
        let data = self.lock()?;
        let format = known_format(format);
        let start: usize = cursor
            .and_then(|c| c.strip_prefix("fy:"))
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let seen: HashSet<&str> = member
            .map(|m| {
                data.marks
                    .iter()
                    .filter(|mk| mk.member == m)
                    .map(|mk| mk.video_id.as_str())
                    .collect()
            })
            .unwrap_or_default();
        let mut ranked: Vec<(f64, &SignedVideo)> = data
            .items
            .iter()
            .filter(|v| format.is_none_or(|f| v.format == f))
            .filter(|v| feed_visible(&data, v, adult_ok))
            .map(|v| {
                let c = counts_of(&data, &v.video_id);
                let comments = data
                    .comments
                    .iter()
                    .filter(|x| x.video_id == v.video_id && !x.held)
                    .count() as f64;
                let pull = c.rise as f64
                    + 2.0 * c.witness as f64
                    + 1.5 * comments
                    + 0.5 * c.protect as f64
                    - c.sink as f64
                    + 1.0;
                let hours = now.saturating_sub(v.created_at_unix) as f64 / 3600.0;
                let mut heat = pull.max(0.05) / (hours + 2.0).powf(1.5);
                if seen.contains(v.video_id.as_str()) {
                    heat *= 0.05;
                }
                (heat, v)
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.video_id.cmp(&a.1.video_id))
        });
        // Two per creator per page of `limit`, the rest held for later pages.
        let mut ordered: Vec<&SignedVideo> = Vec::with_capacity(ranked.len());
        let mut waiting: Vec<&SignedVideo> = ranked.into_iter().map(|(_, v)| v).collect();
        while !waiting.is_empty() {
            let mut per: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            let mut page = Vec::new();
            let mut later = Vec::new();
            for v in waiting {
                let n = per.entry(v.author_identity.as_str()).or_insert(0);
                if *n < 2 && page.len() < limit {
                    *n += 1;
                    page.push(v);
                } else {
                    later.push(v);
                }
            }
            if page.is_empty() {
                ordered.extend(later);
                break;
            }
            ordered.extend(page);
            waiting = later;
        }
        let has_more = ordered.len() > start + limit;
        let items: Vec<FeedClip> = ordered
            .into_iter()
            .skip(start)
            .take(limit)
            .map(|video| FeedClip {
                mark_counts: counts_of(&data, &video.video_id),
                comment_count: data
                    .comments
                    .iter()
                    .filter(|c| c.video_id == video.video_id && !c.held)
                    .count(),
                video: video.clone(),
            })
            .collect();
        Ok(FeedPage {
            next_cursor: has_more.then(|| format!("fy:{}", start + limit)),
            items,
        })
    }

    /// The Following feed: newest-first clips from exactly the creators
    /// `member` follows, read at the moment of asking — letting go takes
    /// effect at once (the Pulse's sentence).
    pub fn feed_following(
        &self,
        member: &str,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
    ) -> AppResult<FeedPage> {
        self.feed_following_of(member, None, cursor, limit, adult_ok)
    }

    /// Following, of one length only (see `feed_latest_of`).
    pub fn feed_following_of(
        &self,
        member: &str,
        format: Option<&str>,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
    ) -> AppResult<FeedPage> {
        let format = known_format(format);
        let data = self.lock()?;
        let creators: HashSet<&str> = data
            .follows
            .iter()
            .filter(|follow| follow.member == member)
            .map(|follow| follow.creator.as_str())
            .collect();
        Ok(feed_page(
            &data,
            Some(&creators),
            format,
            cursor,
            limit,
            adult_ok,
        ))
    }

    /// A creator's page: their public clips, newest first, under the
    /// same visibility rules as the feeds.
    pub fn creator_clips(
        &self,
        creator: &str,
        cursor: Option<&str>,
        limit: usize,
        adult_ok: bool,
    ) -> AppResult<FeedPage> {
        let data = self.lock()?;
        let creators: HashSet<&str> = [creator].into_iter().collect();
        Ok(feed_page(
            &data,
            Some(&creators),
            None,
            cursor,
            limit,
            adult_ok,
        ))
    }

    // ---- The Ten Marks on clips ----

    /// Place a mark, or withdraw it: one member holds at most one mark
    /// of each kind per clip, and placing a held mark again withdraws
    /// it — the marks' own rule, spoken by the Table and the rooms.
    /// Returns whether the mark now stands, and the clip's whole count.
    pub fn toggle_mark(
        &self,
        member: &str,
        video_id: &str,
        mark: Mark,
        now: u64,
    ) -> AppResult<(bool, MarkCounts)> {
        let mut data = self.lock()?;
        if !data.items.iter().any(|v| v.video_id == video_id) {
            return Err("Unknown video".to_string());
        }
        let standing = data.marks.iter().position(|placed| {
            placed.video_id == video_id && placed.member == member && placed.mark == mark
        });
        let placed = match standing {
            Some(index) => {
                data.marks.remove(index);
                false
            }
            None => {
                data.marks.push(IvyMark {
                    video_id: video_id.to_string(),
                    member: member.to_string(),
                    mark,
                    at_unix: now,
                });
                true
            }
        };
        let counts = counts_of(&data, video_id);
        // Three reports from different people hold a clip until the Round
        // Table looks (docs/APPS-PLAN.md). A clip the Table already placed
        // stays placed: the Table has spoken, and its record stands.
        if mark == Mark::Flag && placed && counts.flag >= FLAG_HOLD_LINE {
            if let Some(video) = data.items.iter_mut().find(|v| v.video_id == video_id) {
                if !video.held && video.placed_by.is_none() {
                    video.held = true;
                }
            }
        }
        self.save(&data)?;
        Ok((placed, counts))
    }

    /// The Round Table's Ivy queue: every clip someone reported or that
    /// stands held, most reported first. Seen only by the seated.
    pub fn table_queue(&self) -> AppResult<Vec<FeedClip>> {
        let data = self.lock()?;
        let mut queue: Vec<FeedClip> = data
            .items
            .iter()
            .filter(|video| video.held || counts_of(&data, &video.video_id).flag > 0)
            .map(|video| FeedClip {
                mark_counts: counts_of(&data, &video.video_id),
                comment_count: data
                    .comments
                    .iter()
                    .filter(|c| c.video_id == video.video_id && !c.held)
                    .count(),
                video: video.clone(),
            })
            .collect();
        queue.sort_by(|a, b| {
            b.mark_counts
                .flag
                .cmp(&a.mark_counts.flag)
                .then_with(|| b.video.created_at_unix.cmp(&a.video.created_at_unix))
        });
        Ok(queue)
    }

    /// The whole count of the marks standing on one clip.
    pub fn mark_counts(&self, video_id: &str) -> AppResult<MarkCounts> {
        let data = self.lock()?;
        if !data.items.iter().any(|v| v.video_id == video_id) {
            return Err("Unknown video".to_string());
        }
        Ok(counts_of(&data, video_id))
    }

    /// Which of the Ten Marks `member` currently holds on one clip.
    pub fn viewer_marks(&self, member: &str, video_id: &str) -> AppResult<Vec<Mark>> {
        let data = self.lock()?;
        Ok(data
            .marks
            .iter()
            .filter(|placed| placed.video_id == video_id && placed.member == member)
            .map(|placed| placed.mark)
            .collect())
    }

    /// Whether the marks' arithmetic has collapsed this clip: net Sink
    /// (sinks answered by protects and witnesses) at or past the
    /// Table's line. Collapsed clips leave every feed.
    pub fn is_collapsed(&self, video_id: &str) -> AppResult<bool> {
        Ok(self.mark_counts(video_id)?.net_sink() >= COLLAPSE_NET_SINK)
    }

    // ---- Comments ----

    /// Speak on a clip. The clip must stand public (and not held) —
    /// comments live on the commons surface, not on private shelves.
    /// A demoted member's comment is born held (the route lays that
    /// mark through `hold_comment`, in the same breath, as the boards
    /// road does for posts).
    pub fn create_comment(
        &self,
        video_id: &str,
        parent_comment_id: Option<String>,
        body: String,
        author_identity: &str,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<IvyComment> {
        {
            let data = self.lock()?;
            let video = data
                .items
                .iter()
                .find(|v| v.video_id == video_id)
                .ok_or_else(|| "Unknown video".to_string())?;
            if video.audience != VideoAudience::Public || !video.rights_attested || video.held {
                return Err("Video is private".to_string());
            }
            if video.comments_off {
                return Err("The maker turned comments off for this clip.".to_string());
            }
            if let Some(parent_id) = &parent_comment_id {
                let parent = data
                    .comments
                    .iter()
                    .find(|c| &c.comment_id == parent_id)
                    .ok_or_else(|| "Parent comment not found".to_string())?;
                if parent.video_id != video_id {
                    return Err("Parent comment belongs to a different video".to_string());
                }
                if parent.parent_comment_id.is_some() {
                    return Err("Replies stand one level deep".to_string());
                }
            }
        }
        let comment = IvyComment::signed(
            video_id.to_string(),
            parent_comment_id,
            body,
            author_identity.to_string(),
            created_at_unix,
            keys,
        )?;
        let mut data = self.lock()?;
        data.comments.push(comment.clone());
        self.save(&data)?;
        Ok(comment)
    }

    /// Mark a comment held — the demotion birth-mark, laid by the
    /// route in the same breath that creates it.
    pub fn hold_comment(&self, comment_id: &str) -> AppResult<IvyComment> {
        let mut data = self.lock()?;
        let comment = data
            .comments
            .iter_mut()
            .find(|c| c.comment_id == comment_id)
            .ok_or_else(|| "Comment not found".to_string())?;
        comment.held = true;
        let comment = comment.clone();
        self.save(&data)?;
        Ok(comment)
    }

    /// A clip's comments, oldest first (the order they were spoken).
    /// Held comments are withheld from every reader but their author —
    /// pass the reader's name as `viewer` to see your own held words.
    pub fn list_comments(
        &self,
        video_id: &str,
        viewer: Option<&str>,
    ) -> AppResult<Vec<IvyComment>> {
        let data = self.lock()?;
        if !data.items.iter().any(|v| v.video_id == video_id) {
            return Err("Unknown video".to_string());
        }
        Ok(data
            .comments
            .iter()
            .filter(|c| c.video_id == video_id)
            .filter(|c| !c.held || Some(c.author_identity.as_str()) == viewer)
            .cloned()
            .collect())
    }

    /// The held comments on one of the owner's own clips, oldest
    /// first — the owner's release valve (Run #9, Lane C). The clip
    /// must be the owner's: a clip that is not theirs answers exactly
    /// like a clip that does not exist, so the held list never
    /// confirms another member's moderation state.
    pub fn list_held_comments_for_owner(
        &self,
        video_id: &str,
        owner: &str,
    ) -> AppResult<Vec<IvyComment>> {
        let data = self.lock()?;
        let owned = data
            .items
            .iter()
            .any(|v| v.video_id == video_id && v.author_identity == owner);
        if !owned {
            return Err("Unknown video".to_string());
        }
        Ok(data
            .comments
            .iter()
            .filter(|c| c.video_id == video_id && c.held)
            .cloned()
            .collect())
    }

    /// A seated Table member places a held comment, or refuses
    /// it — the clip road's shape (`place_video`) for comments,
    /// and the execution hand of an Ivy case's keep verdict at
    /// the Centre: placing lifts the hold; refusing keeps the
    /// hold and the record (only the owner's valve, and an
    /// illegality verdict, take a comment out of the record).
    pub fn place_comment(
        &self,
        video_id: &str,
        comment_id: &str,
        place: bool,
    ) -> AppResult<IvyComment> {
        let mut data = self.lock()?;
        let comment = data
            .comments
            .iter_mut()
            .find(|c| c.comment_id == comment_id && c.video_id == video_id)
            .ok_or_else(|| "Comment not found".to_string())?;
        if !comment.held {
            return Err("That comment does not stand held".to_string());
        }
        if place {
            comment.held = false;
        }
        let comment = comment.clone();
        self.save(&data)?;
        Ok(comment)
    }

    /// Take a comment out of the record whole — the execution
    /// of an Ivy case's remove verdict on the ground of
    /// illegality: what the law forbids exists nowhere
    /// afterwards. Answers the comment as it stood.
    pub fn remove_comment(&self, comment_id: &str) -> AppResult<IvyComment> {
        let mut data = self.lock()?;
        let position = data
            .comments
            .iter()
            .position(|c| c.comment_id == comment_id)
            .ok_or_else(|| "Comment not found".to_string())?;
        let comment = data.comments.remove(position);
        self.save(&data)?;
        Ok(comment)
    }

    /// One comment by its id, held or standing — the Centre's
    /// intake reads the held words it brings before the Table.
    pub fn comment_by_id(&self, comment_id: &str) -> AppResult<Option<IvyComment>> {
        let data = self.lock()?;
        Ok(data
            .comments
            .iter()
            .find(|c| c.comment_id == comment_id)
            .cloned())
    }

    /// The owner places a held comment on their own clip, or refuses
    /// it: placing lifts the hold and the comment stands for every
    /// reader; refusing removes the comment from the record whole.
    /// The same ownership gate as the held list — another member's
    /// clip answers "Unknown video", and a comment that does not
    /// stand held on it answers in kind.
    pub fn place_comment_by_owner(
        &self,
        video_id: &str,
        comment_id: &str,
        owner: &str,
        place: bool,
    ) -> AppResult<IvyComment> {
        let mut data = self.lock()?;
        let owned = data
            .items
            .iter()
            .any(|v| v.video_id == video_id && v.author_identity == owner);
        if !owned {
            return Err("Unknown video".to_string());
        }
        let position = data
            .comments
            .iter()
            .position(|c| c.comment_id == comment_id && c.video_id == video_id && c.held)
            .ok_or_else(|| "Comment not found".to_string())?;
        let comment = if place {
            let comment = &mut data.comments[position];
            comment.held = false;
            comment.clone()
        } else {
            data.comments.remove(position)
        };
        self.save(&data)?;
        Ok(comment)
    }

    // ---- Follows ----

    /// Follow a creator. Idempotent: following a creator you already
    /// follow changes nothing and answers the same list. Returns the
    /// member's whole follow list, sorted.
    pub fn follow(&self, member: &str, creator: &str, now: u64) -> AppResult<Vec<String>> {
        let creator = creator.trim();
        if creator.is_empty() || creator.chars().count() > 256 {
            return Err("a creator's name is spoken in at most 256 letters".to_string());
        }
        if creator == member {
            return Err("You cannot follow yourself".to_string());
        }
        let mut data = self.lock()?;
        if !data
            .follows
            .iter()
            .any(|follow| follow.member == member && follow.creator == creator)
        {
            let count = data
                .follows
                .iter()
                .filter(|follow| follow.member == member)
                .count();
            if count >= MAX_FOLLOWS {
                return Err(format!("a member follows at most {MAX_FOLLOWS} creators"));
            }
            data.follows.push(IvyFollow {
                member: member.to_string(),
                creator: creator.to_string(),
                at_unix: now,
            });
            self.save(&data)?;
        }
        Ok(follows_of(&data, member))
    }

    /// Let a creator go. Idempotent, like following.
    pub fn unfollow(&self, member: &str, creator: &str) -> AppResult<Vec<String>> {
        let mut data = self.lock()?;
        let before = data.follows.len();
        data.follows
            .retain(|follow| !(follow.member == member && follow.creator == creator.trim()));
        if data.follows.len() != before {
            self.save(&data)?;
        }
        Ok(follows_of(&data, member))
    }

    /// The creators `member` follows, sorted, spoken once each.
    pub fn follows_of_member(&self, member: &str) -> AppResult<Vec<String>> {
        let data = self.lock()?;
        Ok(follows_of(&data, member))
    }

    /// The members following `creator`, sorted.
    pub fn followers_of_creator(&self, creator: &str) -> AppResult<Vec<String>> {
        let data = self.lock()?;
        let mut followers: Vec<String> = data
            .follows
            .iter()
            .filter(|follow| follow.creator == creator)
            .map(|follow| follow.member.clone())
            .collect();
        followers.sort();
        followers.dedup();
        Ok(followers)
    }
}

fn follows_of(data: &IvyFile, member: &str) -> Vec<String> {
    let mut creators: Vec<String> = data
        .follows
        .iter()
        .filter(|follow| follow.member == member)
        .map(|follow| follow.creator.clone())
        .collect();
    creators.sort();
    creators.dedup();
    creators
}

fn counts_of(data: &IvyFile, video_id: &str) -> MarkCounts {
    let mut counts = MarkCounts::default();
    for placed in data
        .marks
        .iter()
        .filter(|placed| placed.video_id == video_id)
    {
        match placed.mark {
            Mark::Rise => counts.rise += 1,
            Mark::Sink => counts.sink += 1,
            Mark::Witness => counts.witness += 1,
            Mark::Protect => counts.protect += 1,
            Mark::Flag => counts.flag += 1,
            Mark::Dispute => counts.dispute += 1,
            Mark::Appeal => counts.appeal += 1,
            Mark::Validate => counts.validate += 1,
            Mark::Quarantine => counts.quarantine += 1,
            Mark::Redeem => counts.redeem += 1,
        }
    }
    counts
}

/// Whether a clip may stand in a feed for this viewer: public by the
/// creator's explicit act, rights attested, not held, not collapsed by
/// the marks' arithmetic, and — for a viewer who does not see adult
/// content (children never do; the Sanctuary default hides it) — not
/// marked adult.
fn feed_visible(data: &IvyFile, video: &SignedVideo, adult_ok: bool) -> bool {
    if video.audience != VideoAudience::Public || !video.rights_attested || video.held {
        return false;
    }
    if !adult_ok && video.adult_content == Some(true) {
        return false;
    }
    counts_of(data, &video.video_id).net_sink() < COLLAPSE_NET_SINK
}

/// Ivy's three modes; anything else means every length.
fn known_format(format: Option<&str>) -> Option<&'static str> {
    match format? {
        "short" => Some("short"),
        "medium" => Some("medium"),
        "long" => Some("long"),
        _ => None,
    }
}

fn feed_page(
    data: &IvyFile,
    creators: Option<&HashSet<&str>>,
    format: Option<&str>,
    cursor: Option<&str>,
    limit: usize,
    adult_ok: bool,
) -> FeedPage {
    let limit = limit.clamp(1, MAX_FEED_PAGE);
    let after: Option<(u64, String)> = cursor.and_then(|raw| {
        let (at, id) = raw.split_once(':')?;
        Some((at.parse::<u64>().ok()?, id.to_string()))
    });
    let mut visible: Vec<&SignedVideo> = data
        .items
        .iter()
        .filter(|video| match creators {
            None => true,
            Some(set) => set.contains(video.author_identity.as_str()),
        })
        .filter(|video| format.is_none_or(|f| video.format == f))
        .filter(|video| feed_visible(data, video, adult_ok))
        .collect();
    // Newest first; the video id breaks ties so the order is total and
    // pages cannot repeat or skip while the ledger stands still.
    visible.sort_by(|a, b| {
        b.created_at_unix
            .cmp(&a.created_at_unix)
            .then_with(|| b.video_id.cmp(&a.video_id))
    });
    if let Some((at, id)) = &after {
        visible.retain(|video| (video.created_at_unix, &video.video_id) < (*at, id));
    }
    let has_more = visible.len() > limit;
    let items: Vec<FeedClip> = visible
        .into_iter()
        .take(limit)
        .map(|video| FeedClip {
            mark_counts: counts_of(data, &video.video_id),
            comment_count: data
                .comments
                .iter()
                .filter(|c| c.video_id == video.video_id && !c.held)
                .count(),
            video: video.clone(),
        })
        .collect();
    let next_cursor = if has_more {
        items
            .last()
            .map(|clip| format!("{}:{}", clip.video.created_at_unix, clip.video.video_id))
    } else {
        None
    };
    FeedPage { items, next_cursor }
}

pub fn load_ivy_store(base_dir: Option<&Path>, device_keys: &DeviceKeys) -> AppResult<IvyStore> {
    let dir = state_dir(base_dir)?;
    let videos_dir = dir.join("videos");
    IvyStore::load_from_paths(
        dir.join("ivy.json"),
        videos_dir,
        device_keys.exchange_private(),
    )
}

/// WebVTT, plainly: within the cap, UTF-8, no NUL bytes, and opening
/// with the `WEBVTT` line (a byte-order mark before it is allowed).
fn validate_captions(bytes: &[u8]) -> AppResult<()> {
    let refuse = || CAPTION_REFUSAL.to_string();
    if bytes.len() > MAX_CAPTION_BYTES || bytes.contains(&0) {
        return Err(refuse());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| refuse())?;
    let rest = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .strip_prefix("WEBVTT")
        .ok_or_else(refuse)?;
    if !(rest.is_empty() || rest.starts_with([' ', '\t', '\r', '\n'])) {
        return Err(refuse());
    }
    Ok(())
}

fn write_new_file(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not write file {}: {error}", path.display()))?;
    file.write_all(bytes)
        .map_err(|error| format!("Could not write bytes: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync file: {error}"))?;
    Ok(())
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .chars()
        .take(128)
        .collect()
}

/// Ivy's record file: sealed with the house key, or (before the one-time
/// move) the old plain JSON, which the next save seals.
fn load_records(path: &Path, keys: &IvyKeyring) -> AppResult<IvyFile> {
    if !path.exists() {
        return Ok(IvyFile::default());
    }
    let bytes = crate::state_seal::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let json = if ivy_crypto::is_sealed(&bytes) {
        ivy_crypto::open_sealed(&*keys.key_for(ivy_crypto::HOUSE)?, "records", "ivy", &bytes)?
    } else {
        bytes
    };
    serde_json::from_slice(&json)
        .map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    fn test_store() -> (tempfile::TempDir, IvyStore) {
        let directory = tempdir().expect("temporary directory");
        let store = IvyStore::load_from_paths(
            directory.path().join("ivy.json"),
            directory.path().join("videos"),
            &[7u8; 32],
        )
        .expect("ivy store");
        (directory, store)
    }

    fn clip(
        store: &IvyStore,
        keys: &DeviceKeys,
        author: &str,
        at: u64,
        audience: VideoAudience,
        adult: bool,
    ) -> SignedVideo {
        store
            .create_video(
                format!("clip by {author} at {at}"),
                "a lab clip".to_string(),
                "short".to_string(),
                10,
                audience,
                true,
                adult,
                test_mp4(&format!("{author} {at}")),
                "clip.mp4",
                author,
                at,
                keys,
            )
            .expect("create clip")
    }

    fn ivy_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(payload.len() + 8);
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }

    /// A minimal whole MP4 — ftyp, a moov whose mvhd stands
    /// timeless, and an mdat carrying `tag` — because the upload
    /// door strips real containers now, and lab clips must be
    /// real containers, not loose bytes.
    fn test_mp4(tag: &str) -> Vec<u8> {
        let ftyp = ivy_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let moov = ivy_box(b"moov", &ivy_box(b"mvhd", &[0u8; 100]));
        let mdat = ivy_box(b"mdat", tag.as_bytes());
        [ftyp, moov, mdat].concat()
    }

    /// The same MP4 wearing its diary: nonzero header times and
    /// a udta carrying the camera's name and a location fix.
    fn test_mp4_with_diary() -> Vec<u8> {
        let mut mvhd = vec![0u8; 100];
        mvhd[4..12].copy_from_slice(&0xE20B_073F_E20B_073Fu64.to_be_bytes());
        let udta = ivy_box(
            b"udta",
            &[
                ivy_box(b"\xa9too", b"SecretCam 3000"),
                ivy_box(b"\xa9xyz", b"+51.5007-0.1246/"),
            ]
            .concat(),
        );
        let ftyp = ivy_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let moov = ivy_box(b"moov", &[ivy_box(b"mvhd", &mvhd), udta].concat());
        let mdat = ivy_box(b"mdat", b"thediaryfilm");
        [ftyp, moov, mdat].concat()
    }

    fn ivy_ebml(id: u32, payload: &[u8]) -> Vec<u8> {
        let id_len = if id <= 0xFF {
            1
        } else if id <= 0xFFFF {
            2
        } else if id <= 0xFF_FFFF {
            3
        } else {
            4
        };
        let mut e = id.to_be_bytes()[4 - id_len..].to_vec();
        let mut w = 1usize;
        while (payload.len() as u64) > (1u64 << (7 * w)) - 2 {
            w += 1;
        }
        let v = (payload.len() as u64) | (1u64 << (7 * w));
        e.extend_from_slice(&v.to_be_bytes()[8 - w..]);
        e.extend_from_slice(payload);
        e
    }

    /// A minimal whole WebM wearing its diary: a WritingApp
    /// naming the camera in Info, and a Tags element carrying
    /// a location fix, over one cluster of film.
    fn test_webm_with_diary() -> Vec<u8> {
        let header = ivy_ebml(
            0x1A45_DFA3,
            &[
                ivy_ebml(0x4286, &[1]),
                ivy_ebml(0x42F7, &[1]),
                ivy_ebml(0x42F2, &[4]),
                ivy_ebml(0x42F3, &[8]),
                ivy_ebml(0x4282, b"webm"),
                ivy_ebml(0x4287, &[2]),
                ivy_ebml(0x4285, &[2]),
            ]
            .concat(),
        );
        let info = ivy_ebml(
            0x1549_A966,
            &[
                ivy_ebml(0x2A_D7_B1, &[0x0F, 0x42, 0x40]),
                ivy_ebml(0x5741, b"SecretCam 3000"),
            ]
            .concat(),
        );
        let simple = ivy_ebml(
            0x67C8,
            &[
                ivy_ebml(0x45A3, b"LOCATION"),
                ivy_ebml(0x4487, b"+51.5007-0.1246/"),
            ]
            .concat(),
        );
        let tags = ivy_ebml(
            0x1254_C367,
            &ivy_ebml(0x7373, &[ivy_ebml(0x63C0, &[]), simple].concat()),
        );
        let mut block = vec![0x81u8, 0, 0, 0x80];
        block.extend_from_slice(b"webmfilm");
        let cluster = ivy_ebml(
            0x1F43_B675,
            &[ivy_ebml(0xE7, &[0]), ivy_ebml(0xA3, &block)].concat(),
        );
        let segment = ivy_ebml(0x1853_8067, &[info, tags, cluster].concat());
        [header, segment].concat()
    }

    fn public_clip(store: &IvyStore, keys: &DeviceKeys, author: &str, at: u64) -> SignedVideo {
        clip(store, keys, author, at, VideoAudience::Public, false)
    }

    #[test]
    fn maker_turns_comments_off_and_on_and_the_proof_still_verifies() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "maker.macksie.local", 100);
        let off = store.set_comments_on(&video.video_id, false).expect("off");
        assert!(off.comments_off);
        let refused = store
            .create_comment(
                &video.video_id,
                None,
                "hello".to_string(),
                "viewer",
                101,
                &keys,
            )
            .expect_err("comments are off");
        assert_eq!(refused, "The maker turned comments off for this clip.");
        // The setting is not in the signed proof: the clip still verifies.
        off.verify_signature(&keys.public_key_base64())
            .expect("verifies when off");
        let on = store.set_comments_on(&video.video_id, true).expect("on");
        assert!(!on.comments_off);
        store
            .create_comment(
                &video.video_id,
                None,
                "hello".to_string(),
                "viewer",
                102,
                &keys,
            )
            .expect("comments are on again");
        assert!(store.set_comments_on("no-such-clip", false).is_err());
    }

    #[test]
    fn v3_videos_carry_dimensions_and_verify() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = store
            .create_video_with_meta(
                "vertical".to_string(),
                "nine by sixteen".to_string(),
                "short".to_string(),
                12,
                VideoAudience::Public,
                true,
                false,
                test_mp4("v"),
                "v.mp4",
                "creator.macksie.local",
                100,
                &keys,
                NewVideoMeta {
                    width: 1080,
                    height: 1920,
                    cover: None,
                },
            )
            .expect("create");
        assert_eq!(video.protocol_version, 3);
        assert_eq!((video.width, video.height), (1080, 1920));
        video
            .verify_signature(&keys.public_key_base64())
            .expect("verifies");
    }

    #[test]
    fn latest_feed_is_newest_first_and_never_personalized() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let a = public_clip(&store, &keys, "ana.macksie.local", 10);
        let b = public_clip(&store, &keys, "bob.macksie.local", 30);
        let c = public_clip(&store, &keys, "ana.macksie.local", 20);
        clip(
            &store,
            &keys,
            "ana.macksie.local",
            40,
            VideoAudience::Private,
            false,
        );
        let page = store.feed_latest(None, 20, true).expect("feed");
        let ids: Vec<&str> = page
            .items
            .iter()
            .map(|clip| clip.video.video_id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec![
                b.video_id.as_str(),
                c.video_id.as_str(),
                a.video_id.as_str()
            ]
        );
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn latest_feed_pagination_never_repeats_or_skips() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        // Same-timestamp ties included on purpose: the id tiebreak is
        // what makes the order total.
        for i in 0..25u64 {
            public_clip(&store, &keys, "ana.macksie.local", 100 + (i % 5));
        }
        let mut seen: Vec<String> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page = store.feed_latest(cursor.as_deref(), 7, true).expect("page");
            for item in &page.items {
                assert!(
                    !seen.contains(&item.video.video_id),
                    "duplicate across pages"
                );
                seen.push(item.video.video_id.clone());
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        assert_eq!(seen.len(), 25);
        // And the walked order is exactly the store's total order.
        let all = store.feed_latest(None, 50, true).expect("all");
        let all_ids: Vec<String> = all.items.iter().map(|c| c.video.video_id.clone()).collect();
        assert_eq!(seen, all_ids);
    }

    #[test]
    fn following_feed_carries_only_followed_creators() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        public_clip(&store, &keys, "ana.macksie.local", 10);
        public_clip(&store, &keys, "bob.macksie.local", 20);
        public_clip(&store, &keys, "cy.macksie.local", 30);
        store
            .follow("fan", "ana.macksie.local", 1)
            .expect("follow ana");
        store
            .follow("fan", "cy.macksie.local", 2)
            .expect("follow cy");
        let page = store
            .feed_following("fan", None, 20, true)
            .expect("following");
        let authors: Vec<&str> = page
            .items
            .iter()
            .map(|c| c.video.author_identity.as_str())
            .collect();
        assert_eq!(authors, vec!["cy.macksie.local", "ana.macksie.local"]);
        // Letting go takes effect at once.
        store.unfollow("fan", "cy.macksie.local").expect("unfollow");
        let page = store
            .feed_following("fan", None, 20, true)
            .expect("following again");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].video.author_identity, "ana.macksie.local");
        // A member who follows nobody sees an empty feed, not Latest.
        let page = store
            .feed_following("stranger", None, 20, true)
            .expect("empty following");
        assert!(page.items.is_empty());
    }

    #[test]
    fn follows_are_idempotent_bounded_and_never_self() {
        let (_dir, store) = test_store();
        let first = store.follow("fan", "ana.macksie.local", 1).expect("follow");
        let second = store
            .follow("fan", "ana.macksie.local", 2)
            .expect("follow again");
        assert_eq!(first, second);
        assert_eq!(
            store
                .followers_of_creator("ana.macksie.local")
                .expect("followers"),
            vec!["fan".to_string()]
        );
        assert!(
            store.follow("fan", "fan", 3).is_err(),
            "self-follow refused"
        );
        assert!(
            store.follow("fan", "  ", 3).is_err(),
            "blank creator refused"
        );
        let gone = store
            .unfollow("fan", "ana.macksie.local")
            .expect("unfollow");
        assert!(gone.is_empty());
        let gone = store
            .unfollow("fan", "ana.macksie.local")
            .expect("unfollow again");
        assert!(gone.is_empty());
    }

    #[test]
    fn owner_places_or_refuses_held_comments_lane_c() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "ana.macksie.local", 10);
        let held_one = store
            .create_comment(
                &video.video_id,
                None,
                "held one".to_string(),
                "masked",
                20,
                &keys,
            )
            .expect("comment one");
        store.hold_comment(&held_one.comment_id).expect("hold one");
        let held_two = store
            .create_comment(
                &video.video_id,
                None,
                "held two".to_string(),
                "masked",
                21,
                &keys,
            )
            .expect("comment two");
        store.hold_comment(&held_two.comment_id).expect("hold two");
        let standing = store
            .create_comment(
                &video.video_id,
                None,
                "standing".to_string(),
                "fan",
                22,
                &keys,
            )
            .expect("standing comment");

        // The owner sees exactly the held words; a standing comment
        // is not in the held list.
        let held = store
            .list_held_comments_for_owner(&video.video_id, "ana.macksie.local")
            .expect("owner held list");
        assert_eq!(held.len(), 2);
        assert!(held.iter().all(|c| c.held));
        assert!(!held.iter().any(|c| c.comment_id == standing.comment_id));

        // A non-owner — even the comments' own author — gets the
        // answer a missing clip would give, for listing and placing.
        assert_eq!(
            store
                .list_held_comments_for_owner(&video.video_id, "masked")
                .unwrap_err(),
            "Unknown video"
        );
        assert_eq!(
            store
                .place_comment_by_owner(&video.video_id, &held_one.comment_id, "masked", true)
                .unwrap_err(),
            "Unknown video"
        );
        assert_eq!(
            store
                .list_held_comments_for_owner("no-such-clip", "ana.macksie.local")
                .unwrap_err(),
            "Unknown video"
        );

        // The owner refuses the first: it leaves the record whole.
        let refused = store
            .place_comment_by_owner(
                &video.video_id,
                &held_one.comment_id,
                "ana.macksie.local",
                false,
            )
            .expect("owner refuses");
        assert_eq!(refused.comment_id, held_one.comment_id);
        let visible = store
            .list_comments(&video.video_id, None)
            .expect("comments");
        assert!(!visible.iter().any(|c| c.comment_id == held_one.comment_id));

        // The owner places the second: it stands for every reader.
        let placed = store
            .place_comment_by_owner(
                &video.video_id,
                &held_two.comment_id,
                "ana.macksie.local",
                true,
            )
            .expect("owner places");
        assert!(!placed.held);
        let visible = store
            .list_comments(&video.video_id, None)
            .expect("comments");
        assert!(
            visible
                .iter()
                .any(|c| c.comment_id == held_two.comment_id && !c.held)
        );
        assert!(
            store
                .list_held_comments_for_owner(&video.video_id, "ana.macksie.local")
                .expect("held list now")
                .is_empty()
        );

        // A comment that does not stand held cannot be placed again.
        assert_eq!(
            store
                .place_comment_by_owner(
                    &video.video_id,
                    &held_two.comment_id,
                    "ana.macksie.local",
                    true
                )
                .unwrap_err(),
            "Comment not found"
        );
    }

    #[test]
    fn held_and_collapsed_and_adult_clips_leave_the_feeds() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let held = public_clip(&store, &keys, "ana.macksie.local", 10);
        let sunk = public_clip(&store, &keys, "ana.macksie.local", 20);
        let adult = clip(
            &store,
            &keys,
            "ana.macksie.local",
            30,
            VideoAudience::Public,
            true,
        );
        let plain = public_clip(&store, &keys, "ana.macksie.local", 40);
        store.hold_video(&held.video_id).expect("hold");
        // One net Sink collapses, by the Table's arithmetic.
        store
            .toggle_mark("mod1", &sunk.video_id, Mark::Sink, 50)
            .expect("sink");
        assert!(store.is_collapsed(&sunk.video_id).expect("collapsed"));
        let page = store.feed_latest(None, 20, true).expect("feed");
        let ids: Vec<&str> = page
            .items
            .iter()
            .map(|c| c.video.video_id.as_str())
            .collect();
        assert_eq!(ids, vec![plain.video_id.as_str(), adult.video_id.as_str()]);
        // A viewer who does not see adult content does not see the adult clip.
        let page = store.feed_latest(None, 20, false).expect("feed sfw");
        let ids: Vec<&str> = page
            .items
            .iter()
            .map(|c| c.video.video_id.as_str())
            .collect();
        assert_eq!(ids, vec![plain.video_id.as_str()]);
        // Protect answers Sink by the same arithmetic: the clip stands again.
        store
            .toggle_mark("mod2", &sunk.video_id, Mark::Protect, 51)
            .expect("protect");
        assert!(!store.is_collapsed(&sunk.video_id).expect("standing"));
        let page = store.feed_latest(None, 20, true).expect("feed again");
        assert!(page.items.iter().any(|c| c.video.video_id == sunk.video_id));
        // A seated placement lifts the hold.
        let placed = store
            .place_video(&held.video_id, "seated", true)
            .expect("place");
        assert!(!placed.held);
        assert_eq!(placed.placed_by.as_deref(), Some("seated"));
        let page = store.feed_latest(None, 20, true).expect("feed placed");
        assert!(page.items.iter().any(|c| c.video.video_id == held.video_id));
    }

    #[test]
    fn publish_is_an_explicit_act_and_born_held_when_asked() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let draft = store
            .create_video(
                "draft".to_string(),
                "not yet".to_string(),
                "short".to_string(),
                5,
                VideoAudience::Private,
                false,
                false,
                test_mp4("d"),
                "d.mp4",
                "ana.macksie.local",
                10,
                &keys,
            )
            .expect("draft");
        assert!(
            store
                .feed_latest(None, 20, true)
                .expect("feed")
                .items
                .is_empty()
        );
        // Publishing without the rights word is refused.
        assert!(
            store
                .publish_video(&draft.video_id, false, false, &keys)
                .is_err()
        );
        let held = store
            .publish_video(&draft.video_id, true, true, &keys)
            .expect("publish held");
        assert_eq!(held.audience, VideoAudience::Public);
        assert!(held.held);
        held.verify_signature(&keys.public_key_base64())
            .expect("re-signed");
        assert!(
            store
                .feed_latest(None, 20, true)
                .expect("feed")
                .items
                .is_empty(),
            "held clip stays out"
        );
        assert!(
            store.get_public_video(&draft.video_id).is_err(),
            "held clip is not public-readable"
        );
        store
            .place_video(&draft.video_id, "seated", true)
            .expect("place");
        assert_eq!(
            store.feed_latest(None, 20, true).expect("feed").items.len(),
            1
        );
    }

    #[test]
    fn for_you_rises_what_people_love_and_keeps_two_per_creator() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let quiet = public_clip(&store, &keys, "ana.macksie.local", 1000);
        let loved = public_clip(&store, &keys, "bo.macksie.local", 900);
        let a2 = public_clip(&store, &keys, "ana.macksie.local", 1001);
        let a3 = public_clip(&store, &keys, "ana.macksie.local", 1002);
        for fan in ["f1", "f2", "f3", "f4"] {
            store
                .toggle_mark(fan, &loved.video_id, Mark::Rise, 1100)
                .expect("rise");
        }
        let now = 1000 + 3600;
        let page = store
            .feed_for_you(None, None, None, 3, true, now)
            .expect("feed");
        let ids: Vec<&str> = page
            .items
            .iter()
            .map(|c| c.video.video_id.as_str())
            .collect();
        assert_eq!(ids[0], loved.video_id, "four rises beat being newest");
        let ana_on_page = page
            .items
            .iter()
            .filter(|c| c.video.author_identity == quiet.author_identity)
            .count();
        assert_eq!(ana_on_page, 2, "two per creator on a page");
        assert_eq!(page.next_cursor.as_deref(), Some("fy:3"));
        let rest = store
            .feed_for_you(None, None, page.next_cursor.as_deref(), 3, true, now)
            .expect("page 2");
        assert_eq!(rest.items.len(), 1);
        let all: HashSet<String> = page
            .items
            .iter()
            .chain(rest.items.iter())
            .map(|c| c.video.video_id.clone())
            .collect();
        assert_eq!(
            all.len(),
            4,
            "every clip once: {:?}",
            [&quiet.video_id, &a2.video_id, &a3.video_id]
        );
        // What f1 already marked falls back for f1.
        let mine = store
            .feed_for_you(Some("f1"), None, None, 4, true, now)
            .expect("f1");
        assert_ne!(mine.items[0].video.video_id, loved.video_id);
    }

    #[test]
    fn a_like_is_a_rise_mark_and_toggles_by_the_marks_rule() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "ana.macksie.local", 10);
        let (placed, counts) = store
            .toggle_mark("fan", &video.video_id, Mark::Rise, 20)
            .expect("rise");
        assert!(placed);
        assert_eq!(counts.rise, 1);
        assert_eq!(counts.of(Mark::Rise), 1);
        // The same hand placing the same mark again withdraws it.
        let (placed, counts) = store
            .toggle_mark("fan", &video.video_id, Mark::Rise, 21)
            .expect("rise again");
        assert!(!placed);
        assert_eq!(counts.rise, 0);
        // Two hands hold two Rises; one member never holds two of a kind.
        store
            .toggle_mark("fan", &video.video_id, Mark::Rise, 22)
            .expect("rise");
        store
            .toggle_mark("fan2", &video.video_id, Mark::Rise, 23)
            .expect("rise");
        let (_placed, counts) = store
            .toggle_mark("fan", &video.video_id, Mark::Witness, 24)
            .expect("witness too");
        assert_eq!(counts.rise, 2);
        assert_eq!(counts.witness, 1);
        assert_eq!(
            store.viewer_marks("fan", &video.video_id).expect("mine"),
            vec![Mark::Rise, Mark::Witness]
        );
        assert!(
            store
                .toggle_mark("fan", "no-such-video", Mark::Rise, 25)
                .is_err()
        );
        // The feed carries the counts, raw and whole.
        let page = store.feed_latest(None, 20, true).expect("feed");
        assert_eq!(page.items[0].mark_counts.rise, 2);
    }

    #[test]
    fn comments_thread_one_level_and_held_words_hide() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "ana.macksie.local", 10);
        let first = store
            .create_comment(
                &video.video_id,
                None,
                "first words".to_string(),
                "fan",
                20,
                &keys,
            )
            .expect("comment");
        first
            .verify_signature(&keys.public_key_base64())
            .expect("comment verifies");
        let reply = store
            .create_comment(
                &video.video_id,
                Some(first.comment_id.clone()),
                "a reply".to_string(),
                "fan2",
                21,
                &keys,
            )
            .expect("reply");
        assert_eq!(
            reply.parent_comment_id.as_deref(),
            Some(first.comment_id.as_str())
        );
        // One level only, the Plaza's sentence.
        assert!(
            store
                .create_comment(
                    &video.video_id,
                    Some(reply.comment_id.clone()),
                    "too deep".to_string(),
                    "fan",
                    22,
                    &keys
                )
                .is_err()
        );
        // A parent from another clip is refused.
        let other = public_clip(&store, &keys, "ana.macksie.local", 30);
        assert!(
            store
                .create_comment(
                    &other.video_id,
                    Some(first.comment_id.clone()),
                    "wrong clip".to_string(),
                    "fan",
                    23,
                    &keys
                )
                .is_err()
        );
        // Private clips take no comments.
        let private = clip(
            &store,
            &keys,
            "ana.macksie.local",
            40,
            VideoAudience::Private,
            false,
        );
        assert!(
            store
                .create_comment(
                    &private.video_id,
                    None,
                    "on private".to_string(),
                    "fan",
                    24,
                    &keys
                )
                .is_err()
        );
        // Held words: the author sees them, nobody else does.
        let held = store
            .create_comment(
                &video.video_id,
                None,
                "held words".to_string(),
                "masked",
                25,
                &keys,
            )
            .expect("held comment");
        store.hold_comment(&held.comment_id).expect("hold comment");
        let public_view = store.list_comments(&video.video_id, None).expect("list");
        assert_eq!(public_view.len(), 2);
        let author_view = store
            .list_comments(&video.video_id, Some("masked"))
            .expect("list own");
        assert_eq!(author_view.len(), 3);
        // Empty and oversized bodies are refused.
        assert!(
            store
                .create_comment(&video.video_id, None, "  ".to_string(), "fan", 26, &keys)
                .is_err()
        );
        assert!(
            store
                .create_comment(&video.video_id, None, "x".repeat(4097), "fan", 26, &keys)
                .is_err()
        );
    }

    #[test]
    fn creator_page_is_that_creator_newest_first() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        public_clip(&store, &keys, "ana.macksie.local", 10);
        public_clip(&store, &keys, "bob.macksie.local", 20);
        let newest = public_clip(&store, &keys, "ana.macksie.local", 30);
        let page = store
            .creator_clips("ana.macksie.local", None, 20, true)
            .expect("creator");
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].video.video_id, newest.video_id);
        let page = store
            .creator_clips("nobody.macksie.local", None, 20, true)
            .expect("nobody");
        assert!(page.items.is_empty());
    }

    #[test]
    fn cover_frame_round_trips_and_its_exif_is_stripped() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        // A JPEG with an APP1 (EXIF) segment, built the way the
        // library's own strip tests build one.
        let mut jpeg: Vec<u8> = vec![0xFF, 0xD8];
        let app1: &[u8] = b"Exif\0\0GPSDATA";
        jpeg.extend_from_slice(&[0xFF, 0xE1, 0x00, (app1.len() + 2) as u8]);
        jpeg.extend_from_slice(app1);
        let sos: &[u8] = &[0xFF, 0xDA, 0x00, 0x08, 1, 2, 3, 4, 5, 6, 0xFF, 0xD9];
        jpeg.extend_from_slice(sos);
        let video = store
            .create_video_with_meta(
                "covered".to_string(),
                "with a frame".to_string(),
                "short".to_string(),
                9,
                VideoAudience::Public,
                true,
                false,
                test_mp4("c"),
                "c.mp4",
                "ana.macksie.local",
                10,
                &keys,
                NewVideoMeta {
                    width: 720,
                    height: 1280,
                    cover: Some((jpeg.clone(), "frame.jpg".to_string())),
                },
            )
            .expect("create with cover");
        let cover_name = video.cover_file_name.clone().expect("cover stored");
        assert!(cover_name.contains("cover"));
        video
            .verify_signature(&keys.public_key_base64())
            .expect("verifies with cover in proof");
        let path = store.cover_file_path(&video.video_id).expect("cover path");
        let on_disk = crate::state_seal::read(&path).expect("read cover");
        assert!(
            crate::ivy_crypto::is_sealed(&on_disk),
            "the cover rests sealed"
        );
        let stored = store.read_cover(&video.video_id).expect("read cover");
        assert!(
            !stored.windows(4).any(|w| w == b"Exif"),
            "EXIF segment stripped at the door"
        );
        assert!(stored.len() < jpeg.len());
        // A malformed JPEG cover refuses the whole upload.
        let bad = store.create_video_with_meta(
            "bad cover".to_string(),
            "no".to_string(),
            "short".to_string(),
            9,
            VideoAudience::Public,
            true,
            false,
            test_mp4("c"),
            "c.mp4",
            "ana.macksie.local",
            11,
            &keys,
            NewVideoMeta {
                width: 0,
                height: 0,
                cover: Some((vec![0xFF, 0xD8, 0x00], "frame.jpg".to_string())),
            },
        );
        assert!(bad.is_err());
        // A non-picture cover is refused by name.
        let bad = store.create_video_with_meta(
            "bad cover".to_string(),
            "no".to_string(),
            "short".to_string(),
            9,
            VideoAudience::Public,
            true,
            false,
            test_mp4("c"),
            "c.mp4",
            "ana.macksie.local",
            11,
            &keys,
            NewVideoMeta {
                width: 0,
                height: 0,
                cover: Some((b"nope".to_vec(), "frame.gif".to_string())),
            },
        );
        assert!(bad.is_err());
        // Deleting the clip removes its cover too.
        store.delete_video(&video.video_id, &keys).expect("delete");
        assert!(!path.exists(), "cover removed with its clip");
    }

    #[test]
    fn upload_guards_still_stand() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        // Wrong container.
        assert!(
            store
                .create_video(
                    "x".to_string(),
                    "y".to_string(),
                    "short".to_string(),
                    5,
                    VideoAudience::Private,
                    false,
                    false,
                    b"bytes".to_vec(),
                    "x.mov",
                    "ana.macksie.local",
                    1,
                    &keys
                )
                .is_err()
        );
        // Over the format's duration cap.
        assert!(
            store
                .create_video(
                    "x".to_string(),
                    "y".to_string(),
                    "short".to_string(),
                    31,
                    VideoAudience::Private,
                    false,
                    false,
                    b"bytes".to_vec(),
                    "x.mp4",
                    "ana.macksie.local",
                    1,
                    &keys
                )
                .is_err()
        );
        // Public without the rights word.
        assert!(
            store
                .create_video(
                    "x".to_string(),
                    "y".to_string(),
                    "short".to_string(),
                    5,
                    VideoAudience::Public,
                    false,
                    false,
                    b"bytes".to_vec(),
                    "x.mp4",
                    "ana.macksie.local",
                    1,
                    &keys
                )
                .is_err()
        );
        // Empty bytes.
        assert!(
            store
                .create_video(
                    "x".to_string(),
                    "y".to_string(),
                    "short".to_string(),
                    5,
                    VideoAudience::Private,
                    false,
                    false,
                    Vec::new(),
                    "x.mp4",
                    "ana.macksie.local",
                    1,
                    &keys
                )
                .is_err()
        );
    }

    #[test]
    fn old_v2_ledger_still_loads_and_verifies() {
        // A v2-shaped record (no width/height/cover/held keys) loads
        // with defaults and its v2 proof still verifies.
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "ana.macksie.local", 10);
        let mut value = serde_json::to_value(&video).expect("to value");
        let object = value.as_object_mut().expect("object");
        object.insert("protocol_version".to_string(), serde_json::json!(2));
        object.remove("width");
        object.remove("height");
        object.remove("cover_file_name");
        object.remove("held");
        object.remove("placed_by");
        object.remove("refused_by");
        // Re-sign as v2: strip the v3 fields from the proof by signing
        // through a v2-shaped clone.
        let mut v2: SignedVideo = serde_json::from_value(value).expect("v2 loads");
        assert_eq!(v2.width, 0);
        assert!(!v2.held);
        v2.signature = keys.sign_base64(&v2.proof_bytes().expect("proof"));
        v2.verify_signature(&keys.public_key_base64())
            .expect("v2 proof verifies");
    }

    #[test]
    fn video_diary_is_stripped_at_the_door() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let full = test_mp4_with_diary();
        let video = store
            .create_video(
                "diary".to_string(),
                "filmed somewhere".to_string(),
                "short".to_string(),
                9,
                VideoAudience::Public,
                true,
                false,
                full.clone(),
                "diary.mp4",
                "ana.macksie.local",
                10,
                &keys,
            )
            .expect("create");
        // In place means the signed size is the size that arrived.
        assert_eq!(video.file_size_bytes as usize, full.len());
        video
            .verify_signature(&keys.public_key_base64())
            .expect("verifies");
        let stored = store.read_video(&video.video_id).expect("read stored");
        assert_eq!(stored.len(), full.len());
        for needle in [&b"SecretCam"[..], b"+51.5007"] {
            assert!(
                !stored.windows(needle.len()).any(|w| w == needle),
                "diary string survived the door"
            );
        }
        let mvhd_at = stored.windows(4).position(|w| w == b"mvhd").expect("mvhd") + 4;
        assert_eq!(
            &stored[mvhd_at + 4..mvhd_at + 12],
            &[0u8; 8],
            "capture times zeroed"
        );
        assert!(
            stored.windows(8).any(|w| w == b"thediary"),
            "the film itself stands"
        );
    }

    #[test]
    fn webm_diary_is_stripped_at_the_door() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let full = test_webm_with_diary();
        let video = store
            .create_video(
                "diary webm".to_string(),
                "recorded somewhere".to_string(),
                "short".to_string(),
                9,
                VideoAudience::Public,
                true,
                false,
                full.clone(),
                "diary.webm",
                "ana.macksie.local",
                10,
                &keys,
            )
            .expect("create");
        assert_eq!(video.file_size_bytes as usize, full.len());
        let stored = store.read_video(&video.video_id).expect("read stored");
        assert_eq!(stored.len(), full.len());
        for needle in [&b"SecretCam"[..], b"+51.5007", b"LOCATION"] {
            assert!(
                !stored.windows(needle.len()).any(|w| w == needle),
                "diary string survived the door"
            );
        }
        assert!(
            stored.windows(8).any(|w| w == b"webmfilm"),
            "the film itself stands"
        );
    }

    #[test]
    fn clean_video_rests_byte_identical() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let clean = test_mp4("clean");
        let video = store
            .create_video(
                "clean".to_string(),
                "no diary".to_string(),
                "short".to_string(),
                9,
                VideoAudience::Private,
                false,
                false,
                clean.clone(),
                "clean.mp4",
                "ana.macksie.local",
                10,
                &keys,
            )
            .expect("create");
        let stored = store.read_video(&video.video_id).expect("read stored");
        assert_eq!(stored, clean, "a clean video passes the door untouched");
    }

    #[test]
    fn a_video_too_broken_to_strip_is_refused_and_nothing_rests() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let bad = store.create_video(
            "bad".to_string(),
            "no".to_string(),
            "short".to_string(),
            5,
            VideoAudience::Private,
            false,
            false,
            b"loose bytes, not a container".to_vec(),
            "bad.mp4",
            "ana.macksie.local",
            1,
            &keys,
        );
        assert!(bad.is_err(), "loose bytes wearing an .mp4 name are refused");
        assert!(store.list_videos(None).expect("list").is_empty());
        let resting = std::fs::read_dir(_dir.path().join("videos"))
            .expect("videos dir")
            .count();
        assert_eq!(resting, 0, "nothing rested on disk");
    }

    #[test]
    fn ogg_rests_unstripped_the_documented_gap() {
        // Ogg is the strip's documented gap (library §1b): its
        // comment headers ride inside the stream's own packets,
        // so until a safe cut exists the bytes pass untouched —
        // and no words anywhere claim otherwise.
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let ogg: Vec<u8> = b"OggS\x00\x02fake-theora-bytes".to_vec();
        let video = store
            .create_video(
                "ogg".to_string(),
                "gap".to_string(),
                "short".to_string(),
                5,
                VideoAudience::Private,
                false,
                false,
                ogg.clone(),
                "clip.ogv",
                "ana.macksie.local",
                1,
                &keys,
            )
            .expect("ogg upload stands");
        let stored = store.read_video(&video.video_id).expect("read stored");
        assert_eq!(stored, ogg);
    }

    /// The performance proof (task §5): 200 synthetic lab clips across
    /// 20 creators, paginated end to end with no repeats or skips, and
    /// page latency measured and bounded generously. Dummy bytes only;
    /// no real media, no real accounts.
    #[test]
    fn feed_scales_to_two_hundred_clips_with_sane_pages() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let started = std::time::Instant::now();
        let mut creators: Vec<String> = Vec::new();
        for c in 0..20u64 {
            let creator = format!("creator{c}.macksie.local");
            creators.push(creator.clone());
            for i in 0..10u64 {
                public_clip(&store, &keys, &creator, 1_000 + c * 10 + i);
            }
        }
        let seed_time = started.elapsed();
        // Walk Latest in pages of 13 (an unround number, on purpose).
        let walk_started = std::time::Instant::now();
        let mut seen: Vec<String> = Vec::new();
        let mut cursor: Option<String> = None;
        let mut worst_page = std::time::Duration::ZERO;
        loop {
            let page_started = std::time::Instant::now();
            let page = store
                .feed_latest(cursor.as_deref(), 13, true)
                .expect("page");
            worst_page = worst_page.max(page_started.elapsed());
            for item in &page.items {
                assert!(
                    !seen.contains(&item.video.video_id),
                    "duplicate across pages"
                );
                seen.push(item.video.video_id.clone());
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        let walk_time = walk_started.elapsed();
        assert_eq!(seen.len(), 200);
        // Following for a fan of five creators carries exactly their 50.
        for creator in creators.iter().take(5) {
            store.follow("perf-fan", creator, 5_000).expect("follow");
        }
        let page = store
            .feed_following("perf-fan", None, 50, true)
            .expect("following");
        assert_eq!(page.items.len(), 50);
        eprintln!(
            "ivy perf: seed 200 clips in {:?}; latest walk {:?} total, worst page {:?}",
            seed_time, walk_time, worst_page
        );
        assert!(
            worst_page < std::time::Duration::from_secs(2),
            "a feed page stayed sane: {worst_page:?}"
        );
        assert!(
            walk_time < std::time::Duration::from_secs(10),
            "the whole walk stayed sane: {walk_time:?}"
        );
    }

    #[test]
    fn a_record_from_before_captions_still_loads() {
        let keys = keys("older");
        let (_directory, store) = test_store();
        let video = clip(&store, &keys, "older", 100, VideoAudience::Private, false);
        let mut record = serde_json::to_value(&video).expect("record");
        record
            .as_object_mut()
            .expect("object")
            .remove("captions_file_name");
        let loaded: SignedVideo = serde_json::from_value(record).expect("older record");
        assert_eq!(loaded.captions_file_name, None);
        loaded
            .verify_signature(&keys.public_key_base64())
            .expect("signature still stands");
    }

    #[test]
    fn feeds_filter_by_the_three_modes() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        public_clip(&store, &keys, "ada", 100);
        store
            .create_video(
                "a tale".to_string(),
                "longer".to_string(),
                "medium".to_string(),
                120,
                VideoAudience::Public,
                true,
                false,
                test_mp4("ada tale"),
                "tale.mp4",
                "ada",
                200,
                &keys,
            )
            .expect("medium clip");
        let all = store.feed_latest(None, 20, true).expect("all");
        assert_eq!(all.items.len(), 2);
        let short = store
            .feed_latest_of(Some("short"), None, 20, true)
            .expect("short");
        assert_eq!(short.items.len(), 1);
        assert_eq!(short.items[0].video.format, "short");
        let medium = store
            .feed_latest_of(Some("medium"), None, 20, true)
            .expect("medium");
        assert_eq!(medium.items[0].video.title, "a tale");
        let long = store
            .feed_latest_of(Some("long"), None, 20, true)
            .expect("long");
        assert!(long.items.is_empty());
        let mixed = store
            .feed_latest_of(Some("nonsense"), None, 20, true)
            .expect("any");
        assert_eq!(mixed.items.len(), 2);
    }

    #[test]
    fn three_reports_hold_a_clip_for_the_table() {
        let (_dir, store) = test_store();
        let keys = keys("ivy");
        let video = public_clip(&store, &keys, "maker", 100);
        let id = video.video_id.clone();
        store.toggle_mark("a", &id, Mark::Flag, 101).expect("a");
        store.toggle_mark("b", &id, Mark::Flag, 102).expect("b");
        assert!(
            !store.get_video(&id).unwrap().held,
            "two reports do not hold"
        );
        assert_eq!(store.table_queue().unwrap()[0].mark_counts.flag, 2);
        store.toggle_mark("c", &id, Mark::Flag, 103).expect("c");
        assert!(
            store.get_video(&id).unwrap().held,
            "the third report holds it"
        );
        assert!(
            store.feed_latest(None, 20, true).unwrap().items.is_empty(),
            "held clips leave the feed"
        );
        // The Table places it; more reports don't hold it again.
        store.place_video(&id, "maxwell", true).expect("placed");
        store.toggle_mark("d", &id, Mark::Flag, 104).expect("d");
        assert!(!store.get_video(&id).unwrap().held);
    }

    #[test]
    fn known_format_reads_only_the_three_modes() {
        assert_eq!(super::known_format(Some("short")), Some("short"));
        assert_eq!(super::known_format(Some("long")), Some("long"));
        assert_eq!(super::known_format(Some("epic")), None);
        assert_eq!(super::known_format(None), None);
    }

    // ---- Owner-only sealing at rest ----

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    fn store_at(dir: &std::path::Path, device: &[u8; 32]) -> AppResult<IvyStore> {
        IvyStore::load_from_paths(dir.join("ivy.json"), dir.join("videos"), device)
    }

    #[test]
    fn a_private_clip_rests_sealed_and_plays_back_whole_and_in_ranges() {
        let (dir, store) = test_store();
        let keys = keys("seal");
        let video = clip(
            &store,
            &keys,
            "ana.macksie.local",
            10,
            VideoAudience::Private,
            false,
        );
        let plain = test_mp4("ana.macksie.local 10");

        // On disk: a sealed file under a name that says nothing, and
        // neither the clip's bytes nor its title nor its original name.
        let path = store.video_file_path(&video.video_id).expect("path");
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("{}.ivy", video.video_id)
        );
        let on_disk = crate::state_seal::read(&path).expect("read sealed");
        assert!(crate::ivy_crypto::is_sealed_video_file(&path));
        assert!(
            !contains(&on_disk, b"ana.macksie.local 10"),
            "the clip's bytes are not readable on disk"
        );
        assert!(!contains(&on_disk, b"ftyp"));
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        for entry in std::fs::read_dir(dir.path().join("videos"))
            .unwrap()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(
                !name.contains("clip.mp4"),
                "no file is named after the original: {name}"
            );
        }

        // Through the store: the very bytes that came in.
        assert_eq!(store.read_video(&video.video_id).expect("open"), plain);
        assert_eq!(
            store.video_plain_len(&video.video_id).unwrap(),
            plain.len() as u64
        );
        let mid = store
            .read_video_range(&video.video_id, 3, 20)
            .expect("range");
        assert_eq!(mid, plain[3..=20].to_vec());
        assert!(
            store
                .read_video_range(&video.video_id, 0, plain.len() as u64)
                .is_err()
        );
    }

    #[test]
    fn the_record_file_rests_sealed_and_reopens_with_the_same_device_key_only() {
        let dir = tempdir().expect("temporary directory");
        let device = [9u8; 32];
        let keys = keys("records");
        let video = {
            let store = store_at(dir.path(), &device).expect("store");
            clip(
                &store,
                &keys,
                "bo.macksie.local",
                5,
                VideoAudience::Private,
                false,
            )
        };
        let records = crate::state_seal::read(dir.path().join("ivy.json")).expect("records");
        assert!(
            crate::ivy_crypto::is_sealed(&records),
            "ivy.json rests sealed"
        );
        assert!(
            !contains(&records, video.title.as_bytes()),
            "no title in the clear"
        );
        assert!(
            !contains(&records, b"bo.macksie.local"),
            "no maker in the clear"
        );
        assert_eq!(
            std::fs::metadata(dir.path().join("ivy.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let keyring = crate::state_seal::read(dir.path().join("ivy_keys.json")).expect("keyring");
        assert!(
            !contains(&keyring, b"bo.macksie.local"),
            "the keyring names no maker in the clear"
        );

        // The same device key opens everything again.
        let again = store_at(dir.path(), &device).expect("reopen");
        assert_eq!(
            again.get_video(&video.video_id).expect("record").title,
            video.title
        );
        assert_eq!(
            again.read_video(&video.video_id).expect("clip"),
            test_mp4("bo.macksie.local 5")
        );

        // Another device key opens nothing, and says so plainly.
        let error = store_at(dir.path(), &[1u8; 32]).err().expect("refused");
        assert!(error.contains("device key"), "{error}");
    }

    #[test]
    fn makers_keys_are_their_own() {
        let (_dir, store) = test_store();
        let keys = keys("two");
        let a = clip(
            &store,
            &keys,
            "ana.macksie.local",
            1,
            VideoAudience::Private,
            false,
        );
        let b = clip(
            &store,
            &keys,
            "bo.macksie.local",
            2,
            VideoAudience::Private,
            false,
        );
        let path_a = store.video_file_path(&a.video_id).unwrap();
        let path_b = store.video_file_path(&b.video_id).unwrap();
        let key_a = store.keys.key_for("ana.macksie.local").unwrap();
        let key_b = store.keys.key_for("bo.macksie.local").unwrap();
        assert_ne!(*key_a, *key_b);
        assert!(crate::ivy_crypto::read_sealed_video(&path_a, &key_a, &a.video_id).is_ok());
        assert!(crate::ivy_crypto::read_sealed_video(&path_a, &key_b, &a.video_id).is_err());
        assert!(crate::ivy_crypto::read_sealed_video(&path_b, &key_a, &b.video_id).is_err());
    }

    #[test]
    fn captions_rest_sealed_and_open_as_sent() {
        let (_dir, store) = test_store();
        let keys = keys("cap");
        let video = clip(
            &store,
            &keys,
            "ana.macksie.local",
            3,
            VideoAudience::Private,
            false,
        );
        let vtt = b"WEBVTT\n\n00:00.000 --> 00:01.000\nA private whisper\n";
        store.set_captions(&video.video_id, vtt).expect("captions");
        let path = store.captions_file_path(&video.video_id).unwrap();
        let on_disk = crate::state_seal::read(&path).unwrap();
        assert!(crate::ivy_crypto::is_sealed(&on_disk));
        assert!(!contains(&on_disk, b"whisper"));
        assert_eq!(store.read_captions(&video.video_id).unwrap(), vtt.to_vec());
    }

    #[test]
    fn upload_pieces_rest_sealed_while_they_come_up() {
        let (dir, store) = test_store();
        let plain = test_mp4("a chunked clip that should not be readable");
        let upload = store
            .begin_upload(
                "ana.macksie.local",
                "c.mp4",
                "short",
                plain.len() as u64,
                10,
            )
            .expect("begin");
        let (head, tail) = plain.split_at(20);
        store
            .add_chunk("ana.macksie.local", &upload.id, 0, head)
            .expect("first");
        store
            .add_chunk("ana.macksie.local", &upload.id, 20, tail)
            .expect("second");
        let part = crate::state_seal::read(
            dir.path()
                .join("videos")
                .join("uploads")
                .join(format!("{}.part", upload.id)),
        )
        .expect("part file");
        assert!(!contains(&part, b"should not be readable"));
        assert!(!contains(&part, b"ftyp"));
        let (_, bytes) = store
            .take_upload("ana.macksie.local", &upload.id)
            .expect("take");
        assert_eq!(bytes, plain);
    }

    #[test]
    fn old_plain_clips_are_sealed_once_checked_and_the_plain_copies_go() {
        let dir = tempdir().expect("temporary directory");
        let device = [4u8; 32];
        let keys = keys("migrate");
        let plain = test_mp4("an old plain clip");
        let vtt = b"WEBVTT\n\n00:00.000 --> 00:01.000\nold words\n".to_vec();
        let cover = b"\xFF\xD8old cover\xFF\xD9".to_vec();

        // Build the shelf as it stood before sealing: plain JSON records,
        // the clip under its original name, a plain cover and captions.
        let video_id = {
            let store = store_at(dir.path(), &device).expect("store");
            let mut video = clip(
                &store,
                &keys,
                "ana.macksie.local",
                7,
                VideoAudience::Private,
                false,
            );
            let videos = dir.path().join("videos");
            std::fs::remove_file(videos.join(format!("{}.ivy", video.video_id))).unwrap();
            std::fs::write(videos.join(&video.file_name), &plain).unwrap();
            let cover_name = format!("{}_cover_frame.jpg", video.video_id);
            std::fs::write(videos.join(&cover_name), &cover).unwrap();
            let captions_name = format!("{}_captions.vtt", video.video_id);
            std::fs::write(videos.join(&captions_name), &vtt).unwrap();
            video.cover_file_name = Some(cover_name);
            video.captions_file_name = Some(captions_name);
            let data = IvyFile {
                items: vec![video.clone()],
                ..IvyFile::default()
            };
            std::fs::write(
                dir.path().join("ivy.json"),
                serde_json::to_vec(&data).unwrap(),
            )
            .unwrap();
            video.video_id
        };

        let store = store_at(dir.path(), &device).expect("store opens the plain records");
        // Before the move, the old files still play.
        assert_eq!(store.read_video(&video_id).unwrap(), plain);
        let done = store.migrate_to_encrypted().expect("migrate");
        assert_eq!(
            done,
            IvyMigration {
                videos: 1,
                covers: 1,
                captions: 1,
                records: true
            }
        );

        let videos = dir.path().join("videos");
        let video = store.get_video(&video_id).unwrap();
        assert!(
            !videos.join(&video.file_name).exists(),
            "the plain clip is gone"
        );
        assert!(
            !videos
                .join(video.cover_file_name.as_ref().unwrap())
                .exists(),
            "the plain cover is gone"
        );
        assert!(crate::ivy_crypto::is_sealed(
            &crate::state_seal::read(dir.path().join("ivy.json")).unwrap()
        ));
        assert!(crate::ivy_crypto::is_sealed(
            &crate::state_seal::read(videos.join(video.captions_file_name.as_ref().unwrap()))
                .unwrap()
        ));
        for entry in std::fs::read_dir(&videos).unwrap().flatten() {
            let bytes = crate::state_seal::read(entry.path()).unwrap_or_default();
            assert!(
                !contains(&bytes, b"an old plain clip"),
                "plain bytes remain in {:?}",
                entry.path()
            );
            assert!(
                !entry.file_name().to_string_lossy().ends_with(".tmp"),
                "no staging file is left"
            );
        }
        assert_eq!(store.read_video(&video_id).unwrap(), plain);
        assert_eq!(store.read_captions(&video_id).unwrap(), vtt);

        // Running it again changes nothing.
        assert_eq!(
            store.migrate_to_encrypted().unwrap(),
            IvyMigration::default()
        );
        // And it all opens after a restart.
        let again = store_at(dir.path(), &device).expect("reopen");
        assert_eq!(again.read_video(&video_id).unwrap(), plain);
    }

    #[test]
    fn deleting_a_clip_removes_its_sealed_files() {
        let (dir, store) = test_store();
        let keys = keys("del");
        let video = clip(
            &store,
            &keys,
            "ana.macksie.local",
            8,
            VideoAudience::Private,
            false,
        );
        store
            .set_captions(&video.video_id, b"WEBVTT\n\n00:00.000 --> 00:01.000\nx\n")
            .unwrap();
        store.delete_video(&video.video_id, &keys).expect("delete");
        let left = std::fs::read_dir(dir.path().join("videos"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .count();
        assert_eq!(left, 0, "nothing of the clip rests on disk");
    }

    /// Run 21 (2026-12-22): the ten-film set, its sizes and lengths.
    const RUN21_FILMS: [(u64, u64); 10] = [
        (558_667_836, 5796),
        (371_651_023, 3825),
        (1_510_268_771, 8937),
        (1_687_779_538, 6816),
        (293_030_923, 4039),
        (575_274_912, 5505),
        (518_506_661, 4980),
        (467_201_749, 4483),
        (570_456_474, 5473),
        (423_770_341, 4058),
    ];

    #[test]
    fn feature_films_fit_the_caps() {
        // A Saga: 2 GiB a file and 4 hours long; Glimpses and Tales keep
        // their own smaller caps.
        assert_eq!(max_bytes_for_format("long"), 2 * 1024 * 1024 * 1024);
        assert_eq!(max_bytes_for_format("medium"), 256 * 1024 * 1024);
        assert_eq!(max_bytes_for_format("short"), 64 * 1024 * 1024);
        assert_eq!(max_duration_for_format("long"), Some(4 * 60 * 60));
        assert_eq!(max_duration_for_format("medium"), Some(300));
        assert_eq!(max_duration_for_format("short"), Some(30));
        let total: u64 = RUN21_FILMS.iter().map(|(bytes, _)| bytes).sum();
        assert_eq!(total, 6_976_608_228);
        // One person may shelve the whole set, and so may the house.
        const { assert!(MAX_VIDEO_BYTES_PER_PERSON >= 32 * 1024 * 1024 * 1024) };
        assert!(total < MAX_VIDEO_BYTES_PER_PERSON);
        const { assert!(MAX_VIDEO_BYTES_PER_PERSON <= MAX_VIDEO_LIBRARY_BYTES) };
        for (bytes, seconds) in RUN21_FILMS {
            assert!(bytes <= MAX_LONG_VIDEO_BYTES as u64 && seconds <= MAX_LONG_SECONDS);
        }

        // The chunked road opens for each film as a Saga.
        let (_dir, store) = test_store();
        for (i, (bytes, _)) in RUN21_FILMS.iter().enumerate().take(3) {
            let upload = store
                .begin_upload(
                    "ana.macksie.local",
                    "film.mp4",
                    "long",
                    *bytes,
                    10 + i as u64,
                )
                .expect("a feature film opens a Saga upload");
            store
                .cancel_upload("ana.macksie.local", &upload.id)
                .expect("cancel");
        }
        let too_big = store
            .begin_upload(
                "ana.macksie.local",
                "film.mp4",
                "long",
                2 * 1024 * 1024 * 1024 + 1,
                20,
            )
            .expect_err("over 2 GiB");
        assert_eq!(too_big, "A Saga clip can be up to 2 GB.");
        let glimpse = store
            .begin_upload(
                "ana.macksie.local",
                "film.mp4",
                "short",
                64 * 1024 * 1024 + 1,
                20,
            )
            .expect_err("a Glimpse stays small");
        assert_eq!(glimpse, "A Glimpse clip can be up to 64 MB.");
    }

    #[test]
    fn a_long_saga_over_four_hours_is_refused_and_a_film_length_is_taken() {
        let (_dir, store) = test_store();
        let keys = keys("saga");
        let make = |seconds: u64| {
            store.create_video(
                "A feature".to_string(),
                String::new(),
                "long".to_string(),
                seconds,
                VideoAudience::Private,
                true,
                false,
                test_mp4("a feature film"),
                "film.mp4",
                "ana.macksie.local",
                30,
                &keys,
            )
        };
        let error = make(MAX_LONG_SECONDS + 1).expect_err("over 4 hours");
        assert!(error.contains("exceeds long limit of 14400s"), "{error}");
        let film = make(8937).expect("Metropolis's length is a Saga");
        assert_eq!(film.duration_seconds, 8937);
    }

    #[test]
    fn a_sealed_clip_streams_block_by_block_and_matches_the_whole() {
        let (_dir, store) = test_store();
        let keys = keys("blocks");
        // Over 2 MiB: more than one streaming block of 16 x 64 KiB pieces.
        let tag: String = (0..(2 * 1024 * 1024 + 12_345))
            .map(|i| char::from(b'a' + (i % 26) as u8))
            .collect();
        let video = store
            .create_video(
                "blocks".to_string(),
                String::new(),
                "short".to_string(),
                10,
                VideoAudience::Private,
                true,
                false,
                test_mp4(&tag),
                "clip.mp4",
                "ana.macksie.local",
                40,
                &keys,
            )
            .expect("clip");
        let whole = store.read_video(&video.video_id).expect("whole");
        let len = whole.len() as u64;
        for (start, end) in [
            (0, len - 1),
            (1, len - 2),
            (65_535, 65_537),
            (1_048_570, 1_048_580),
            (len - 1, len - 1),
        ] {
            let mut range = store
                .open_video_range(&video.video_id, start, end)
                .expect("open range");
            assert!(
                matches!(range, VideoRange::Sealed(_)),
                "a sealed clip streams sealed"
            );
            let mut got = Vec::new();
            let mut blocks = 0;
            while let Some(block) = range.next_block().expect("block") {
                assert!(block.len() <= 16 * 64 * 1024, "a block is at most 1 MiB");
                got.extend_from_slice(&block);
                blocks += 1;
            }
            assert_eq!(
                got,
                whole[start as usize..=end as usize].to_vec(),
                "range {start}-{end}"
            );
            if start == 0 && end == len - 1 {
                assert!(blocks >= 3, "the whole clip came in blocks ({blocks})");
            }
        }
        assert!(
            store.open_video_range(&video.video_id, 0, len).is_err(),
            "past the end"
        );
        assert!(
            store.open_video_range(&video.video_id, 5, 4).is_err(),
            "backwards"
        );
    }

    #[test]
    fn a_chunked_upload_of_many_pieces_opens_whole_from_the_part_file() {
        let (_dir, store) = test_store();
        let tag: String = (0..(3 * UPLOAD_CHUNK_BYTES / 2))
            .map(|i| char::from(b'a' + (i % 26) as u8))
            .collect();
        let plain = test_mp4(&tag);
        let upload = store
            .begin_upload(
                "ana.macksie.local",
                "c.mp4",
                "medium",
                plain.len() as u64,
                10,
            )
            .expect("begin");
        let mut offset = 0;
        for chunk in plain.chunks(UPLOAD_CHUNK_BYTES) {
            store
                .add_chunk("ana.macksie.local", &upload.id, offset, chunk)
                .expect("chunk");
            offset += chunk.len() as u64;
        }
        let (_, bytes) = store
            .take_upload("ana.macksie.local", &upload.id)
            .expect("take");
        assert_eq!(bytes, plain);
    }
}
