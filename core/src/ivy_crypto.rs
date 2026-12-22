//! Ivy at rest: owner-only encryption for clips and Ivy's own records
//! (Maxwell, 2026-12-20: "encrypt everything that's private").
//!
//! Keys
//! - Every clip owner has one 256-bit key of their own. The house has one
//!   more, for Ivy's record file (`ivy.json`: titles, descriptions,
//!   follows, hearts, comments).
//! - The keys rest in `ivy_keys.json` (0600), each sealed with AES-256-GCM
//!   under a wrapping key drawn from this Core's own device exchange key
//!   (HMAC-SHA256). The device key itself rests in `keys.json`, which the
//!   Core can lock with the platform credential store. So the clips, the
//!   records and `ivy_keys.json` copied anywhere else (a backup, a synced
//!   folder, a stolen disk) cannot be opened without this Core's device key.
//! - Each file gets its own subkey: HMAC-SHA256(owner key, purpose, id, salt).
//!
//! Formats
//! - Video files are sealed in 64 KiB pieces, so a player's byte range
//!   opens only the pieces it touches. Header: magic `MKIVYV1\0`, a 16-byte
//!   salt, the plain length (u64), the piece size (u32). Piece `i` is
//!   AES-256-GCM with the nonce `i` and the header as associated data, so
//!   pieces cannot be reordered, swapped between files, or cut short.
//! - Small files (records, covers, captions) are one sealed box: magic
//!   `MKIVYS1\0`, a 16-byte salt, a 12-byte nonce, the ciphertext.
//! - Upload pieces in flight are sealed with a key that lives only in
//!   memory; a restart drops them, exactly as it already did.
//!
//! What this does not do: the Core on the owner's machine still holds the
//! device key, so it can open every clip it serves (it has to, to stream
//! them). A member's clip resting on someone else's house is readable by
//! that house's Core. True end-to-end (only the member's own device can
//! open it) needs the apps to decrypt, and is not built.

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use zeroize::Zeroizing;

use crate::error::AppResult;

pub const VIDEO_MAGIC: &[u8; 8] = b"MKIVYV1\0";
pub const SEALED_MAGIC: &[u8; 8] = b"MKIVYS1\0";
const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 12;
const TAG_BYTES: usize = 16;
/// The plain size of one sealed piece of a video.
pub const PIECE_BYTES: usize = 64 * 1024;
/// magic(8) + salt(16) + plain length(8) + piece size(4).
const VIDEO_HEADER_BYTES: usize = 8 + SALT_BYTES + 8 + 4;
/// The owner name under which the house keeps its own key (no member
/// can carry a NUL in their name).
pub const HOUSE: &str = "\0house";
const WRAP_LABEL: &[u8] = b"macksie-ivy-key-wrap-v1";

type Key = Zeroizing<[u8; 32]>;

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    UnwrapErr(SysRng).fill_bytes(&mut bytes);
    bytes
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> Key {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key);
    let mut context = ring::hmac::Context::with_key(&key);
    for part in parts {
        // Length-prefixed, so ("ab","c") and ("a","bc") never collide.
        context.update(&(part.len() as u64).to_be_bytes());
        context.update(part);
    }
    let tag = context.sign();
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(tag.as_ref());
    out
}

fn cipher(key: &[u8; 32]) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key).expect("a 32-byte key")
}

fn subkey(owner_key: &[u8; 32], purpose: &str, id: &str, salt: &[u8]) -> Key {
    hmac(
        owner_key,
        &[
            b"macksie-ivy-file-v1",
            purpose.as_bytes(),
            id.as_bytes(),
            salt,
        ],
    )
}

fn piece_nonce(index: u64) -> [u8; NONCE_BYTES] {
    let mut nonce = [0u8; NONCE_BYTES];
    nonce[4..].copy_from_slice(&index.to_be_bytes());
    nonce
}

// ---------------------------------------------------------------------------
// The keyring
// ---------------------------------------------------------------------------

#[derive(Default, Deserialize, Serialize)]
struct KeyFile {
    version: u8,
    /// label -> base64(nonce(12) || sealed key). A label is a keyed hash
    /// of the owner's name, so the file does not say who has clips here.
    keys: BTreeMap<String, String>,
}

/// The owners' keys, sealed on disk under this Core's device key.
pub struct IvyKeyring {
    path: PathBuf,
    wrap: Key,
    /// label -> open key
    open: Mutex<BTreeMap<String, Key>>,
}

impl std::fmt::Debug for IvyKeyring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IvyKeyring")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl IvyKeyring {
    /// Open (or start) the keyring at `path`, sealed under a key drawn from
    /// the device's exchange private key.
    pub fn open(path: PathBuf, device_exchange_private: &[u8; 32]) -> AppResult<Self> {
        let wrap = hmac(device_exchange_private, &[WRAP_LABEL]);
        let ring = Self {
            path,
            wrap,
            open: Mutex::new(BTreeMap::new()),
        };
        if ring.path.exists() {
            fs::set_permissions(&ring.path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Could not secure {}: {e}", ring.path.display()))?;
            let file = ring.read_file()?;
            let mut open = ring
                .open
                .lock()
                .map_err(|_| "Ivy keys are busy.".to_string())?;
            for (label, sealed) in &file.keys {
                open.insert(label.clone(), ring.unwrap_key(label, sealed)?);
            }
        }
        Ok(ring)
    }

    fn read_file(&self) -> AppResult<KeyFile> {
        let text = crate::state_seal::read_to_string(&self.path)
            .map_err(|e| format!("Could not read {}: {e}", self.path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("Invalid Ivy key file: {e}"))
    }

    /// The on-disk name for an owner's key: a keyed hash, so only this
    /// device can tell whose key it is.
    fn label(&self, owner: &str) -> String {
        hmac(&*self.wrap, &[b"macksie-ivy-owner-v1", owner.as_bytes()])
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn unwrap_key(&self, label: &str, sealed: &str) -> AppResult<Key> {
        let bytes = STANDARD
            .decode(sealed)
            .map_err(|_| "Invalid Ivy key encoding".to_string())?;
        if bytes.len() != NONCE_BYTES + 32 + TAG_BYTES {
            return Err("Invalid Ivy key length".to_string());
        }
        let (nonce, body) = bytes.split_at(NONCE_BYTES);
        let plain = Zeroizing::new(
            cipher(&self.wrap)
                .decrypt(Nonce::from_slice(nonce), Payload { msg: body, aad: label.as_bytes() })
                .map_err(|_| {
                    "Ivy's keys do not open with this Core's device key. Restore the device key (keys.json) that sealed them.".to_string()
                })?,
        );
        let mut key = Zeroizing::new([0u8; 32]);
        key.copy_from_slice(&plain);
        Ok(key)
    }

    /// The owner's key, made (and kept, sealed) the first time it is asked for.
    pub fn key_for(&self, owner: &str) -> AppResult<Key> {
        let label = self.label(owner);
        let mut open = self
            .open
            .lock()
            .map_err(|_| "Ivy keys are busy.".to_string())?;
        if let Some(key) = open.get(&label) {
            return Ok(key.clone());
        }
        let key: Key = Zeroizing::new(random::<32>());
        let nonce = random::<NONCE_BYTES>();
        let body = cipher(&self.wrap)
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: key.as_slice(),
                    aad: label.as_bytes(),
                },
            )
            .map_err(|_| "Could not seal an Ivy key".to_string())?;
        let mut sealed = nonce.to_vec();
        sealed.extend_from_slice(&body);
        let mut file = if self.path.exists() {
            self.read_file()?
        } else {
            KeyFile {
                version: 1,
                keys: BTreeMap::new(),
            }
        };
        file.version = 1;
        file.keys.insert(label.clone(), STANDARD.encode(sealed));
        write_atomic(
            &self.path,
            serde_json::to_string_pretty(&file)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
        open.insert(label, key.clone());
        Ok(key)
    }

    /// Whether an owner already has a key (an owner without one has
    /// nothing encrypted to lose).
    pub fn has_key(&self, owner: &str) -> bool {
        let label = self.label(owner);
        self.open
            .lock()
            .map(|open| open.contains_key(&label))
            .unwrap_or(false)
    }
}

/// Write `bytes` to `path` through a 0600 temporary file and one rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let tmp = path.with_extension(format!(
        "{}tmp",
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| format!("{e}."))
            .unwrap_or_default()
    ));
    let _ = fs::remove_file(&tmp);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("Could not keep {}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// Small sealed boxes: records, covers, captions
// ---------------------------------------------------------------------------

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(SEALED_MAGIC)
}

pub fn seal(owner_key: &[u8; 32], purpose: &str, id: &str, plain: &[u8]) -> AppResult<Vec<u8>> {
    let salt = random::<SALT_BYTES>();
    let nonce = random::<NONCE_BYTES>();
    let key = subkey(owner_key, purpose, id, &salt);
    let mut out = Vec::with_capacity(8 + SALT_BYTES + NONCE_BYTES + plain.len() + TAG_BYTES);
    out.extend_from_slice(SEALED_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    let aad = out.clone();
    let body = cipher(&key)
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: &aad,
            },
        )
        .map_err(|_| "Could not seal an Ivy file".to_string())?;
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn open_sealed(
    owner_key: &[u8; 32],
    purpose: &str,
    id: &str,
    sealed: &[u8],
) -> AppResult<Vec<u8>> {
    let head = 8 + SALT_BYTES + NONCE_BYTES;
    if !is_sealed(sealed) || sealed.len() < head + TAG_BYTES {
        return Err("Not a sealed Ivy file".to_string());
    }
    let salt = &sealed[8..8 + SALT_BYTES];
    let nonce = &sealed[8 + SALT_BYTES..head];
    let key = subkey(owner_key, purpose, id, salt);
    cipher(&key)
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: &sealed[head..],
                aad: &sealed[..head],
            },
        )
        .map_err(|_| {
            "An Ivy file did not open: it was changed, or it belongs to another key.".to_string()
        })
}

// ---------------------------------------------------------------------------
// Video files, sealed in pieces
// ---------------------------------------------------------------------------

/// Whether the file at `path` is a sealed Ivy video.
pub fn is_sealed_video_file(path: &Path) -> bool {
    let mut magic = [0u8; 8];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && &magic == VIDEO_MAGIC
}

/// The size a sealed video of `plain_len` bytes takes on disk.
pub fn sealed_video_len(plain_len: u64) -> u64 {
    let pieces = plain_len.div_ceil(PIECE_BYTES as u64);
    VIDEO_HEADER_BYTES as u64 + plain_len + pieces * TAG_BYTES as u64
}

/// Seal `plain` into a new file at `path` (0600, created fresh), one piece
/// at a time, so a big clip is never held twice in memory.
pub fn write_sealed_video(
    path: &Path,
    owner_key: &[u8; 32],
    video_id: &str,
    plain: &[u8],
) -> AppResult<()> {
    let salt = random::<SALT_BYTES>();
    let mut header = Vec::with_capacity(VIDEO_HEADER_BYTES);
    header.extend_from_slice(VIDEO_MAGIC);
    header.extend_from_slice(&salt);
    header.extend_from_slice(&(plain.len() as u64).to_be_bytes());
    header.extend_from_slice(&(PIECE_BYTES as u32).to_be_bytes());
    let key = subkey(owner_key, "video", video_id, &salt);
    let aes = cipher(&key);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("Could not write file {}: {e}", path.display()))?;
    let mut write = |bytes: &[u8]| {
        file.write_all(bytes)
            .map_err(|e| format!("Could not write bytes: {e}"))
    };
    write(&header)?;
    for (index, piece) in plain.chunks(PIECE_BYTES).enumerate() {
        let sealed = aes
            .encrypt(
                Nonce::from_slice(&piece_nonce(index as u64)),
                Payload {
                    msg: piece,
                    aad: &header,
                },
            )
            .map_err(|_| "Could not seal a video piece".to_string())?;
        write(&sealed)?;
    }
    file.sync_all()
        .map_err(|e| format!("Could not sync file: {e}"))
}

struct VideoHeader {
    bytes: [u8; VIDEO_HEADER_BYTES],
    plain_len: u64,
    piece: u64,
}

fn read_header(file: &mut File) -> AppResult<VideoHeader> {
    let mut bytes = [0u8; VIDEO_HEADER_BYTES];
    file.read_exact(&mut bytes)
        .map_err(|_| "Not a sealed Ivy video".to_string())?;
    if &bytes[..8] != VIDEO_MAGIC {
        return Err("Not a sealed Ivy video".to_string());
    }
    let plain_len = u64::from_be_bytes(bytes[24..32].try_into().expect("8 bytes"));
    let piece = u32::from_be_bytes(bytes[32..36].try_into().expect("4 bytes")) as u64;
    if piece == 0 || piece > 16 * 1024 * 1024 {
        return Err("A sealed Ivy video names an impossible piece size".to_string());
    }
    Ok(VideoHeader {
        bytes,
        plain_len,
        piece,
    })
}

/// The plain length of the sealed video at `path`.
pub fn sealed_video_plain_len(path: &Path) -> AppResult<u64> {
    let mut file = File::open(path).map_err(|e| format!("Could not read video file: {e}"))?;
    Ok(read_header(&mut file)?.plain_len)
}

/// The plain bytes `start..=end` of a sealed video, opened a few pieces
/// at a time as they are asked for, so a stream of a 2 GiB film never
/// holds more than one block in memory.
pub struct SealedVideoRange {
    file: File,
    aes: Aes256Gcm,
    header: VideoHeader,
    start: u64,
    end: u64,
    next_index: u64,
    last_index: u64,
    buffer: Vec<u8>,
}

impl std::fmt::Debug for SealedVideoRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SealedVideoRange")
            .field("start", &self.start)
            .field("end", &self.end)
            .finish_non_exhaustive()
    }
}

/// Plain bytes handed out per block by a streaming read: 16 pieces.
pub const RANGE_BLOCK_PIECES: u64 = 16;

/// Open the sealed video at `path` for the plain bytes `start..=end`:
/// the header and the file's length are checked here, before any byte
/// is promised; the pieces are opened by `next_block`.
pub fn open_sealed_video_range(
    path: &Path,
    owner_key: &[u8; 32],
    video_id: &str,
    start: u64,
    end: u64,
) -> AppResult<SealedVideoRange> {
    let mut file = File::open(path).map_err(|e| format!("Could not read video file: {e}"))?;
    let header = read_header(&mut file)?;
    if header.plain_len == 0 || start > end || end >= header.plain_len {
        return Err("That range is outside the video".to_string());
    }
    // The file must be exactly as long as its header says: a cut file
    // (its last pieces dropped) is refused, never played short.
    let on_disk = file
        .metadata()
        .map_err(|e| format!("Could not read video file: {e}"))?
        .len();
    let pieces = header.plain_len.div_ceil(header.piece);
    if on_disk != VIDEO_HEADER_BYTES as u64 + header.plain_len + pieces * TAG_BYTES as u64 {
        return Err("A sealed Ivy video is the wrong length: it was changed or cut".to_string());
    }
    let key = subkey(
        owner_key,
        "video",
        video_id,
        &header.bytes[8..8 + SALT_BYTES],
    );
    let aes = cipher(&key);
    let first = start / header.piece;
    let last = end / header.piece;
    let sealed_piece = header.piece + TAG_BYTES as u64;
    file.seek(SeekFrom::Start(
        VIDEO_HEADER_BYTES as u64 + first * sealed_piece,
    ))
    .map_err(|e| format!("Could not read video file: {e}"))?;
    let buffer = vec![0u8; sealed_piece as usize];
    Ok(SealedVideoRange {
        file,
        aes,
        header,
        start,
        end,
        next_index: first,
        last_index: last,
        buffer,
    })
}

impl SealedVideoRange {
    /// How many plain bytes the whole range holds.
    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The next plain bytes of the range (up to `max_pieces` pieces'
    /// worth), or None once the range is all handed out. A piece that
    /// does not open is an error, never skipped.
    pub fn next_block(&mut self, max_pieces: u64) -> AppResult<Option<Vec<u8>>> {
        if self.next_index > self.last_index {
            return Ok(None);
        }
        let stop = self.last_index.min(self.next_index + max_pieces.max(1) - 1);
        let piece = self.header.piece;
        let mut out = Vec::with_capacity(((stop - self.next_index + 1) * piece) as usize);
        for index in self.next_index..=stop {
            let plain_here = piece.min(self.header.plain_len - index * piece);
            let want = (plain_here + TAG_BYTES as u64) as usize;
            self.file
                .read_exact(&mut self.buffer[..want])
                .map_err(|e| format!("Could not read video file: {e}"))?;
            let plain = Zeroizing::new(
                self.aes
                    .decrypt(Nonce::from_slice(&piece_nonce(index)), Payload { msg: &self.buffer[..want], aad: &self.header.bytes })
                    .map_err(|_| "A video piece did not open: the file was changed, or it belongs to another key.".to_string())?,
            );
            let piece_start = index * piece;
            let from = self.start.saturating_sub(piece_start) as usize;
            let to = ((self.end - piece_start).min(plain_here - 1) + 1) as usize;
            out.extend_from_slice(&plain[from..to]);
        }
        self.next_index = stop + 1;
        Ok(Some(out))
    }
}

/// Open the plain bytes `start..=end` of the sealed video at `path`,
/// reading and opening only the pieces that range touches.
pub fn read_sealed_video_range(
    path: &Path,
    owner_key: &[u8; 32],
    video_id: &str,
    start: u64,
    end: u64,
) -> AppResult<Vec<u8>> {
    let mut range = open_sealed_video_range(path, owner_key, video_id, start, end)?;
    let mut out = Vec::with_capacity(range.len() as usize);
    while let Some(block) = range.next_block(RANGE_BLOCK_PIECES)? {
        out.extend_from_slice(&block);
    }
    Ok(out)
}

/// Open the whole sealed video at `path`.
pub fn read_sealed_video(path: &Path, owner_key: &[u8; 32], video_id: &str) -> AppResult<Vec<u8>> {
    let len = sealed_video_plain_len(path)?;
    if len == 0 {
        return Ok(Vec::new());
    }
    read_sealed_video_range(path, owner_key, video_id, 0, len - 1)
}

// ---------------------------------------------------------------------------
// Upload pieces in flight
// ---------------------------------------------------------------------------

/// The key one chunked upload's pieces are sealed with. It lives only in
/// memory, with the upload; a restart drops both.
#[derive(Clone)]
pub struct UploadKey(Key);

impl std::fmt::Debug for UploadKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UploadKey([redacted])")
    }
}

impl UploadKey {
    pub fn generate() -> Self {
        Self(Zeroizing::new(random::<32>()))
    }

    /// One appended record: length(u32) || sealed piece; the record's
    /// index is its nonce, so pieces cannot be reordered.
    pub fn seal_record(&self, index: u64, plain: &[u8]) -> AppResult<Vec<u8>> {
        let sealed = cipher(&self.0)
            .encrypt(Nonce::from_slice(&piece_nonce(index)), plain)
            .map_err(|_| "Could not seal an upload piece".to_string())?;
        let mut out = (sealed.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    /// Open every record of a `.part` file, in order.
    pub fn open_records(&self, sealed: &[u8]) -> AppResult<Vec<u8>> {
        self.open_records_from(sealed, sealed.len() as u64)
    }

    /// Open every record read from `reader`, in order, one record at a
    /// time: a 2 GiB Saga's `.part` is never held whole beside its plain
    /// bytes. `expected_plain` only sizes the buffer up front.
    pub fn open_records_from<R: Read>(
        &self,
        mut reader: R,
        expected_plain: u64,
    ) -> AppResult<Vec<u8>> {
        let aes = cipher(&self.0);
        let mut out = Vec::with_capacity(expected_plain.min(isize::MAX as u64) as usize);
        let mut record = Vec::new();
        let mut index = 0u64;
        loop {
            let mut len_bytes = [0u8; 4];
            match read_full(&mut reader, &mut len_bytes)? {
                0 => break,
                4 => {}
                _ => return Err("An upload piece was cut short".to_string()),
            }
            let len = u32::from_be_bytes(len_bytes) as usize;
            if len > crate::ivy::UPLOAD_CHUNK_BYTES + TAG_BYTES {
                return Err("An upload piece was cut short".to_string());
            }
            record.resize(len, 0);
            if read_full(&mut reader, &mut record)? != len {
                return Err("An upload piece was cut short".to_string());
            }
            let plain = aes
                .decrypt(Nonce::from_slice(&piece_nonce(index)), record.as_slice())
                .map_err(|_| "An upload piece did not open".to_string())?;
            out.extend_from_slice(&plain);
            index += 1;
        }
        Ok(out)
    }
}

/// Fill `buf` from `reader` as far as it goes; the count read (short
/// only at the end of the stream).
fn read_full<R: Read>(reader: &mut R, buf: &mut [u8]) -> AppResult<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(format!("Could not read the upload: {e}")),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn device_secret(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    fn plain(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 31 % 251) as u8).collect()
    }

    #[test]
    fn keys_are_per_owner_sealed_on_disk_and_reopen_with_the_same_device_key() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("ivy_keys.json");
        let ring = IvyKeyring::open(path.clone(), &device_secret(7)).unwrap();
        let ana = ring.key_for("ana").unwrap();
        let bo = ring.key_for("bo").unwrap();
        assert_ne!(*ana, *bo, "every owner has a key of their own");
        let on_disk = crate::state_seal::read(&path).unwrap();
        assert!(
            !on_disk.windows(32).any(|w| w == ana.as_slice()),
            "no raw key rests on disk"
        );
        let text = String::from_utf8_lossy(&on_disk);
        assert!(
            !text.contains("\"ana\"") && !text.contains("\"bo\""),
            "the key file names no owner: {text}"
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let again = IvyKeyring::open(path.clone(), &device_secret(7)).unwrap();
        assert_eq!(
            *again.key_for("ana").unwrap(),
            *ana,
            "the same key comes back"
        );
        let error = IvyKeyring::open(path, &device_secret(8)).unwrap_err();
        assert!(
            error.contains("device key"),
            "another device key cannot open them: {error}"
        );
    }

    #[test]
    fn sealed_boxes_open_only_with_their_key_purpose_and_id() {
        let key = [3u8; 32];
        let other = [4u8; 32];
        let boxed = seal(&key, "captions", "v1", b"WEBVTT\n\nhello").unwrap();
        assert!(is_sealed(&boxed));
        assert!(!boxed.windows(5).any(|w| w == b"hello"));
        assert_eq!(
            open_sealed(&key, "captions", "v1", &boxed).unwrap(),
            b"WEBVTT\n\nhello"
        );
        assert!(
            open_sealed(&other, "captions", "v1", &boxed).is_err(),
            "another owner's key"
        );
        assert!(
            open_sealed(&key, "captions", "v2", &boxed).is_err(),
            "moved to another clip"
        );
        assert!(
            open_sealed(&key, "cover", "v1", &boxed).is_err(),
            "used for another purpose"
        );
        let mut changed = boxed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(
            open_sealed(&key, "captions", "v1", &changed).is_err(),
            "a changed byte"
        );
    }

    #[test]
    fn videos_seal_in_pieces_and_any_range_opens_exactly() {
        let dir = tempdir().unwrap();
        let key = [9u8; 32];
        for len in [
            1usize,
            100,
            PIECE_BYTES - 1,
            PIECE_BYTES,
            PIECE_BYTES + 1,
            3 * PIECE_BYTES + 777,
        ] {
            let path = dir.path().join(format!("v{len}.ivy"));
            let bytes = plain(len);
            write_sealed_video(&path, &key, "vid", &bytes).unwrap();
            assert!(is_sealed_video_file(&path));
            assert_eq!(
                fs::metadata(&path).unwrap().len(),
                sealed_video_len(len as u64)
            );
            assert_eq!(sealed_video_plain_len(&path).unwrap(), len as u64);
            assert_eq!(read_sealed_video(&path, &key, "vid").unwrap(), bytes);
            let l = len as u64;
            for (s, e) in [
                (0, 0),
                (0, l - 1),
                (l / 2, l - 1),
                (l - 1, l - 1),
                (l / 3, (l / 3 + PIECE_BYTES as u64 + 5).min(l - 1)),
            ] {
                let got = read_sealed_video_range(&path, &key, "vid", s, e).unwrap();
                assert_eq!(
                    got,
                    bytes[s as usize..=e as usize].to_vec(),
                    "len {len} range {s}-{e}"
                );
            }
            assert!(
                read_sealed_video_range(&path, &key, "vid", 0, l).is_err(),
                "past the end"
            );
        }
    }

    #[test]
    fn a_sealed_video_refuses_the_wrong_key_another_id_a_changed_byte_or_a_cut() {
        let dir = tempdir().unwrap();
        let key = [9u8; 32];
        let path = dir.path().join("v.ivy");
        let bytes = plain(2 * PIECE_BYTES + 10);
        write_sealed_video(&path, &key, "vid", &bytes).unwrap();
        let raw = crate::state_seal::read(&path).unwrap();
        assert!(
            !raw.windows(64).any(|w| w == &bytes[1000..1064]),
            "no plain run rests on disk"
        );
        assert!(read_sealed_video(&path, &[1u8; 32], "vid").is_err());
        assert!(read_sealed_video(&path, &key, "other").is_err());
        let mut changed = raw.clone();
        changed[VIDEO_HEADER_BYTES + 5] ^= 1;
        fs::write(&path, &changed).unwrap();
        assert!(read_sealed_video_range(&path, &key, "vid", 0, 10).is_err());
        let sealed_piece = PIECE_BYTES + TAG_BYTES;
        fs::write(&path, &raw[..raw.len() - (10 + TAG_BYTES)]).unwrap();
        assert!(
            read_sealed_video_range(&path, &key, "vid", 0, 10).is_err(),
            "cut short"
        );
        // Two pieces swapped: each opens only at its own place.
        let mut swapped = raw[..VIDEO_HEADER_BYTES].to_vec();
        swapped.extend_from_slice(
            &raw[VIDEO_HEADER_BYTES + sealed_piece..VIDEO_HEADER_BYTES + 2 * sealed_piece],
        );
        swapped.extend_from_slice(&raw[VIDEO_HEADER_BYTES..VIDEO_HEADER_BYTES + sealed_piece]);
        swapped.extend_from_slice(&raw[VIDEO_HEADER_BYTES + 2 * sealed_piece..]);
        fs::write(&path, &swapped).unwrap();
        assert!(
            read_sealed_video_range(&path, &key, "vid", 0, 10).is_err(),
            "pieces reordered"
        );
    }

    #[test]
    fn upload_records_open_in_order_and_only_with_their_key() {
        let key = UploadKey::generate();
        let mut part = Vec::new();
        for (i, piece) in [b"first ".as_slice(), b"second ", b"third"]
            .iter()
            .enumerate()
        {
            part.extend_from_slice(&key.seal_record(i as u64, piece).unwrap());
        }
        assert!(!part.windows(6).any(|w| w == b"second"));
        assert_eq!(key.open_records(&part).unwrap(), b"first second third");
        assert!(UploadKey::generate().open_records(&part).is_err());
        assert!(key.open_records(&part[..part.len() - 3]).is_err());
        assert_eq!(format!("{key:?}"), "UploadKey([redacted])");
    }
}
