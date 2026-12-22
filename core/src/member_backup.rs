//! Member backup protocol — the invite tree is the backup tree.
//!
//! v2 (2026-11-28): the world is the whole state directory, not just
//! its top level. The walk is recursive and the manifest (version 2)
//! names files by relative path, so the voice notes in `talk-media/`
//! travel with everything else. Restores read manifest versions 1
//! and 2. The crypto, the envelope, and the trickle are unchanged
//! from v1 — only the world's shape grew.
//!
//! A member's Core seals its world into encrypted boxes and stores them
//! with its inviter's Core (the "holder"). The holder stores ciphertext
//! only: it can verify integrity (content-addressed chunks, a signed
//! manifest envelope) but holds no key that opens a box.
//!
//! Construction, in one paragraph: a random 32-byte member backup key
//! (MBK) lives in the member's state dir (`backup-key`, mode 0600). The
//! MBK is wrapped under an Argon2id key derived from a one-time-shown
//! recovery code; the wrapped envelope is stored both locally and with
//! the holder, so a member who loses every device needs exactly three
//! written facts to come back: the holder's address, the pairing
//! token, and the recovery code. State files are split into 1 MiB
//! plaintext chunks; each chunk is AES-256-GCM encrypted under the MBK
//! with a nonce derived from the chunk's plaintext hash, so identical
//! plaintext chunks produce identical stored blobs (dedup across
//! snapshots for this member; the holder learns chunk equality within
//! one member's boxes and nothing else — the standard convergent
//! encryption caveat, accepted for v1). Stored blobs are named by
//! their SHA-256, so any tampering is detected before decryption is
//! even attempted, and the GCM tag is the second lock. The manifest
//! (file list, plaintext hashes, chunk ids) is itself encrypted under
//! the MBK; the holder sees only a signed envelope around it.
//!
//! The trickle: a member-side ledger counts bytes actually sent per
//! calendar day against `backup_daily_limit_bytes` (default 10 GiB,
//! the founder's design figure). A run that hits the limit stops
//! cleanly and reports the deferred remainder; the next run resumes
//! (chunks the holder already has are skipped and never counted).
//! Restores are never rate-limited.
//!
//! Transport is a small HTTP/1.1 surface the holder serves only when
//! `backup_holder_enabled` is set (`member-backup serve`), authenticated
//! by a per-member pairing token the holder issues (`member-backup
//! pair`). The token itself never crosses the wire (security audit
//! F3, 2026-12-01): each request carries a timestamp, a fresh nonce,
//! and an HMAC-SHA256 signature over method, path, timestamp, nonce
//! and the body's hash, keyed by the SHA-256 of the pairing token —
//! the one digest the holder already stores — so a LAN watcher who
//! captures a request holds no credential and cannot replay it
//! (the holder remembers nonces inside the five-minute freshness
//! window, the house idiom of the Kin grant and vault roads).
//! On the LAN this is Core↔Core directly; the door relay is
//! the away-from-home path later and is deliberately not entangled
//! here. Everything is config-gated and off by default.

use crate::{
    config::load_core_config,
    crypto,
    error::AppResult,
    identity,
    key_derivation::derive_argon2id,
    paths::{secure_state_dir, state_dir, write_private_file, write_private_file_atomic},
};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

pub const CHUNK_BYTES: usize = 1 << 20;
pub const DEFAULT_DAILY_LIMIT_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const DEFAULT_QUOTA_BYTES_PER_MEMBER: u64 = 20 * 1024 * 1024 * 1024;
pub const DEFAULT_HOLDER_PORT: u16 = 17445;

const MANIFEST_AAD: &[u8] = b"macksie-member-backup-manifest-v1";
const RECOVERY_AAD: &[u8] = b"macksie-member-backup-recovery-v1";
const BACKUP_KEY_FILE: &str = "backup-key";
const RECOVERY_FILE: &str = "backup-recovery.json";
const LEDGER_FILE: &str = "backup-ledger.json";
const HOLDER_TOKEN_FILE: &str = "backup-holder-token";
const PAIRINGS_FILE: &str = "backup-pairings.json";
const HELD_DIR: &str = "held-backups";
const LAST_RUN_FILE: &str = "backup-last-run.json";
const SCHEDULE_FILE: &str = "backup-schedule.json";

/// The automatic schedule's cadence: a member's backup is due once
/// a day by default (`backup_interval_seconds` in core.json can
/// retune it; the production default stays daily).
pub const DEFAULT_BACKUP_INTERVAL_SECONDS: u64 = 86_400;

/// How often the backup sweep wakes to ask whether a backup is due.
pub const BACKUP_SWEEP_SECONDS: u64 = 60;

/// State files that never travel: the MBK itself (it travels only in
/// wrapped form), the daily ledger (local bookkeeping), the door
/// credential (device-bound; a restored member re-provisions the door),
/// and the live socket. Since v2 the walk is recursive — the world's
/// subdirectories travel with it, `talk-media/` (the voice notes)
/// first among them — under three standing refusals: `held-backups/`
/// never travels (those boxes are another member's sealed copies;
/// this member is their holder, never their source), hidden entries
/// never travel at any depth, and symlinks never travel (the walk
/// follows only real files in real directories).
const EXCLUDED_FILES: &[&str] = &[
    BACKUP_KEY_FILE,
    LEDGER_FILE,
    "door-credential",
    "macksie-core.sock",
    LAST_RUN_FILE,
    SCHEDULE_FILE,
];

// ---------------------------------------------------------------------------
// Data shapes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryEnvelope {
    pub version: u8,
    pub salt: String,
    pub nonce: String,
    pub wrapped_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub chunks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u8,
    pub member: String,
    pub snapshot_id: String,
    pub created_at_unix: u64,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotEnvelope {
    pub version: u8,
    pub member: String,
    pub member_pubkey: String,
    pub snapshot_id: String,
    pub created_at_unix: u64,
    pub manifest_sha256: String,
    pub manifest: String,
    pub recovery: RecoveryEnvelope,
    pub signature: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Ledger {
    day: String,
    sent_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Pairing {
    member: String,
    token_sha256: String,
    #[serde(default)]
    pubkey: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Pairings {
    pairings: Vec<Pairing>,
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    pub snapshot_id: String,
    pub files: usize,
    pub chunks_total: usize,
    pub chunks_sent: usize,
    pub bytes_sent: u64,
    pub chunks_deferred: usize,
    pub bytes_deferred: u64,
    pub complete: bool,
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Days since the Unix epoch, as a string key for the daily ledger.
#[cfg(test)]
fn today_key() -> String {
    day_key_for(now_unix())
}

/// The ledger's day key for an arbitrary moment: days since the
/// Unix epoch, as a string. The sweep drives runs at explicit
/// moments, so the day a run belongs to must be the run's own.
fn day_key_for(now: u64) -> String {
    format!("{}", now / 86_400)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut rng = UnwrapErr(SysRng);
    let mut bytes = [0_u8; N];
    rng.fill_bytes(&mut bytes);
    bytes
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn sanitize_member(member: &str) -> AppResult<String> {
    if member.is_empty()
        || !member
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!(
            "Invalid member name for backup storage: {member:?}"
        ));
    }
    Ok(member.to_string())
}

// ---------------------------------------------------------------------------
// Recovery code: Crockford base32 over the raw bytes, shown in groups.
// ---------------------------------------------------------------------------

const BASE32_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in data {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

#[cfg(test)]
fn base32_decode(text: &str) -> AppResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for ch in text.chars() {
        if ch == '-' || ch.is_whitespace() {
            continue;
        }
        let ch = ch.to_ascii_uppercase();
        let value = BASE32_ALPHABET
            .iter()
            .position(|&c| c as char == ch)
            .ok_or_else(|| format!("Recovery code contains an invalid character: {ch}"))?;
        buffer = (buffer << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

fn recovery_code_display(raw: &[u8]) -> String {
    let encoded = base32_encode(raw);
    encoded
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("-")
}

// ---------------------------------------------------------------------------
// The member backup key and its recovery wrapping
// ---------------------------------------------------------------------------

fn load_mbk(base_dir: Option<&Path>) -> AppResult<Option<Zeroizing<[u8; 32]>>> {
    let path = state_dir(base_dir)?.join(BACKUP_KEY_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = crate::state_seal::read(&path)
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let key: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "backup-key is not 32 bytes; refusing to use it".to_string())?;
    Ok(Some(Zeroizing::new(key)))
}

fn wrap_mbk(mbk: &[u8; 32], recovery_secret: &str, salt: &[u8; 16]) -> AppResult<RecoveryEnvelope> {
    let key = derive_argon2id(
        recovery_secret,
        salt,
        crate::key_derivation::MEMORY_KIB,
        crate::key_derivation::ITERATIONS,
        crate::key_derivation::PARALLELISM,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Could not build recovery cipher: {e}"))?;
    let nonce_bytes = random_bytes::<12>();
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: mbk.as_slice(),
                aad: RECOVERY_AAD,
            },
        )
        .map_err(|e| format!("Could not wrap the backup key: {e}"))?;
    Ok(RecoveryEnvelope {
        version: 1,
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce_bytes),
        wrapped_key: STANDARD.encode(ciphertext),
    })
}

fn unwrap_mbk(
    envelope: &RecoveryEnvelope,
    recovery_secret: &str,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let salt = STANDARD
        .decode(&envelope.salt)
        .map_err(|e| format!("Invalid recovery envelope salt: {e}"))?;
    let key = derive_argon2id(
        recovery_secret,
        &salt,
        crate::key_derivation::MEMORY_KIB,
        crate::key_derivation::ITERATIONS,
        crate::key_derivation::PARALLELISM,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Could not build recovery cipher: {e}"))?;
    let nonce = STANDARD
        .decode(&envelope.nonce)
        .map_err(|e| format!("Invalid recovery envelope nonce: {e}"))?;
    let wrapped = STANDARD
        .decode(&envelope.wrapped_key)
        .map_err(|e| format!("Invalid recovery envelope key: {e}"))?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &wrapped,
                aad: RECOVERY_AAD,
            },
        )
        .map_err(|_| {
            "The recovery code did not open the backup key. Check the code and try again."
                .to_string()
        })?;
    let mbk: [u8; 32] = plain
        .try_into()
        .map_err(|_| "Unwrapped backup key has the wrong length".to_string())?;
    Ok(Zeroizing::new(mbk))
}

/// Creates the MBK + recovery envelope on first use. Returns the recovery
/// code to show the member exactly once, or `None` if backup was already
/// set up (the code cannot be shown again — that is the point).
pub fn setup_backup(base_dir: Option<&Path>, reset: bool) -> AppResult<Option<String>> {
    let state = secure_state_dir(base_dir)?;
    let key_path = state.join(BACKUP_KEY_FILE);
    if key_path.exists() && !reset {
        return Ok(None);
    }
    let mbk = random_bytes::<32>();
    let secret_raw = random_bytes::<20>();
    let code = recovery_code_display(&secret_raw);
    let salt = random_bytes::<16>();
    let envelope = wrap_mbk(&mbk, &code, &salt)?;
    write_private_file(&key_path, mbk)?;
    let text = serde_json::to_string_pretty(&envelope)
        .map_err(|e| format!("Could not serialize recovery envelope: {e}"))?;
    write_private_file(&state.join(RECOVERY_FILE), format!("{text}\n"))?;
    Ok(Some(code))
}

fn load_recovery_envelope(base_dir: Option<&Path>) -> AppResult<RecoveryEnvelope> {
    let path = state_dir(base_dir)?.join(RECOVERY_FILE);
    let text = crate::state_seal::read_to_string(&path)
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid recovery envelope: {e}"))
}

// ---------------------------------------------------------------------------
// Chunk encryption (deterministic per member: dedup across snapshots)
// ---------------------------------------------------------------------------

fn chunk_nonce(mbk: &[u8; 32], plaintext_sha256_hex: &str, index: u64) -> [u8; 12] {
    let mut hasher = Sha256::new();
    hasher.update(mbk);
    hasher.update(b"macksie-chunk-nonce-v1");
    hasher.update(plaintext_sha256_hex.as_bytes());
    hasher.update(index.to_be_bytes());
    let digest = hasher.finalize();
    let mut nonce = [0_u8; 12];
    nonce.copy_from_slice(&digest[..12]);
    nonce
}

/// Encrypts one plaintext chunk. The stored blob is `nonce || ciphertext`
/// and its id is the blob's SHA-256 hex.
fn encrypt_chunk(
    mbk: &[u8; 32],
    plaintext_sha256_hex: &str,
    index: u64,
    plaintext: &[u8],
) -> AppResult<(String, Vec<u8>)> {
    let cipher =
        Aes256Gcm::new_from_slice(mbk).map_err(|e| format!("Could not build chunk cipher: {e}"))?;
    let nonce = chunk_nonce(mbk, plaintext_sha256_hex, index);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext)
        .map_err(|e| format!("Could not encrypt a backup chunk: {e}"))?;
    let mut blob = nonce.to_vec();
    blob.extend_from_slice(&ciphertext);
    Ok((sha256_hex(&blob), blob))
}

fn decrypt_chunk(mbk: &[u8; 32], blob: &[u8]) -> AppResult<Vec<u8>> {
    if blob.len() < 12 + 16 {
        return Err("A stored backup chunk is too short to be genuine".to_string());
    }
    let cipher =
        Aes256Gcm::new_from_slice(mbk).map_err(|e| format!("Could not build chunk cipher: {e}"))?;
    cipher
        .decrypt(Nonce::from_slice(&blob[..12]), &blob[12..])
        .map_err(|_| "A backup chunk failed its integrity check (GCM tag)".to_string())
}

// ---------------------------------------------------------------------------
// Snapshot construction (member side)
// ---------------------------------------------------------------------------

struct BuiltChunk {
    id: String,
    blob: Vec<u8>,
}

struct BuiltSnapshot {
    manifest: Manifest,
    chunks: Vec<BuiltChunk>,
}

/// The member's world, as the manifest names it: every real file
/// under the state dir, named by its `/`-separated relative path,
/// sorted. Top-level names are unchanged from v1, so a v1 manifest
/// and a v2 manifest describe the same top of the world.
fn member_world_files(state: &Path) -> AppResult<Vec<String>> {
    let mut names = Vec::new();
    collect_world_files(state, state, &mut names)?;
    names.sort();
    Ok(names)
}

fn collect_world_files(root: &Path, dir: &Path, names: &mut Vec<String>) -> AppResult<()> {
    for entry in
        fs::read_dir(dir).map_err(|e| format!("Could not inspect {}: {e}", dir.display()))?
    {
        let entry = entry.map_err(|e| format!("Could not inspect a state entry: {e}"))?;
        // DirEntry::file_type does not follow symlinks, so a symlink
        // is neither file nor dir here and never travels.
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Could not inspect {}: {e}", entry.path().display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if file_type.is_dir() {
            // Held boxes are another member's sealed copies. This
            // member holds them; they are never a source.
            if dir == root && name == HELD_DIR {
                continue;
            }
            collect_world_files(root, &entry.path(), names)?;
        } else if file_type.is_file() {
            if dir == root && EXCLUDED_FILES.contains(&name.as_str()) {
                continue;
            }
            let relative = entry
                .path()
                .strip_prefix(root)
                .map_err(|_| "A world file escaped its root".to_string())?
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            names.push(relative);
        }
    }
    Ok(())
}

/// A manifest name the restore will write: a safe relative path in
/// exactly the shape the walk produces — `/`-separated, never
/// absolute, no backslashes, and no empty, `.`, `..`, or hidden
/// component at any depth. Anything else is a tampered manifest
/// trying to write outside the member's world, or into its hidden
/// corners, and the restore refuses the whole snapshot for it.
fn safe_relative_path(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.contains('\\') {
        return false;
    }
    name.split('/')
        .all(|part| !part.is_empty() && part != "." && part != ".." && !part.starts_with('.'))
}

/// The member this Core's backups speak for: `backup_member_name`
/// when the operator has set it, otherwise the node's identity.
/// The manifest, the envelope, and the holder's pairing all key on
/// this name — it is the member's name in the backup tree.
fn member_name(base_dir: Option<&Path>) -> AppResult<String> {
    let config = load_core_config(base_dir)?;
    if let Some(name) = config
        .backup_member_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return sanitize_member(name);
    }
    Ok(identity::load_identity(base_dir)?.identity)
}

fn build_snapshot(base_dir: Option<&Path>, mbk: &[u8; 32]) -> AppResult<BuiltSnapshot> {
    let state = state_dir(base_dir)?;
    let member = member_name(base_dir)?;
    let snapshot_id = uuid::Uuid::new_v4().to_string();
    let mut files = Vec::new();
    let mut chunks: Vec<BuiltChunk> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for name in member_world_files(&state)? {
        let data = std::fs::read(state.join(&name)) // byte for byte: sealed files travel sealed, with keys.json
            .map_err(|e| format!("Could not read state file {name}: {e}"))?;
        let file_sha = sha256_hex(&data);
        let mut ids = Vec::new();
        for (index, piece) in data.chunks(CHUNK_BYTES).enumerate() {
            let (id, blob) = encrypt_chunk(mbk, &file_sha, index as u64, piece)?;
            ids.push(id.clone());
            if seen.insert(id.clone()) {
                chunks.push(BuiltChunk { id, blob });
            }
        }
        if data.is_empty() {
            // An empty file has no chunks; its hash alone carries it.
        }
        files.push(ManifestFile {
            name,
            size: data.len() as u64,
            sha256: file_sha,
            chunks: ids,
        });
    }
    Ok(BuiltSnapshot {
        manifest: Manifest {
            version: 2,
            member: member.clone(),
            snapshot_id,
            created_at_unix: now_unix(),
            files,
        },
        chunks,
    })
}

fn encrypt_manifest(mbk: &[u8; 32], manifest: &Manifest) -> AppResult<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(mbk)
        .map_err(|e| format!("Could not build manifest cipher: {e}"))?;
    let nonce_bytes = random_bytes::<12>();
    let plain = serde_json::to_vec(manifest)
        .map_err(|e| format!("Could not serialize the backup manifest: {e}"))?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &plain,
                aad: MANIFEST_AAD,
            },
        )
        .map_err(|e| format!("Could not encrypt the backup manifest: {e}"))?;
    let mut blob = nonce_bytes.to_vec();
    blob.extend_from_slice(&ciphertext);
    Ok(blob)
}

fn decrypt_manifest(mbk: &[u8; 32], blob: &[u8]) -> AppResult<Manifest> {
    if blob.len() < 12 + 16 {
        return Err("The stored backup manifest is too short to be genuine".to_string());
    }
    let cipher = Aes256Gcm::new_from_slice(mbk)
        .map_err(|e| format!("Could not build manifest cipher: {e}"))?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&blob[..12]),
            Payload {
                msg: &blob[12..],
                aad: MANIFEST_AAD,
            },
        )
        .map_err(|_| "The backup manifest failed its integrity check".to_string())?;
    serde_json::from_slice(&plain).map_err(|e| format!("Invalid backup manifest: {e}"))
}

fn sign_envelope(
    base_dir: Option<&Path>,
    manifest: &Manifest,
    manifest_blob: &[u8],
    recovery: RecoveryEnvelope,
) -> AppResult<SnapshotEnvelope> {
    let keys = crypto::load_device_keys(base_dir)?;
    let manifest_sha256 = sha256_hex(manifest_blob);
    let signed = format!(
        "{}:{}:{}",
        manifest.snapshot_id, manifest_sha256, manifest.created_at_unix
    );
    let signature = keys.sign_base64(signed.as_bytes());
    Ok(SnapshotEnvelope {
        version: 1,
        member: manifest.member.clone(),
        member_pubkey: keys.public_key_base64(),
        snapshot_id: manifest.snapshot_id.clone(),
        created_at_unix: manifest.created_at_unix,
        manifest_sha256,
        manifest: STANDARD.encode(manifest_blob),
        recovery,
        signature,
    })
}

fn verify_envelope_signature(envelope: &SnapshotEnvelope) -> AppResult<()> {
    let pubkey_bytes = STANDARD
        .decode(&envelope.member_pubkey)
        .map_err(|e| format!("Invalid member public key in envelope: {e}"))?;
    let pubkey: [u8; 32] = pubkey_bytes
        .try_into()
        .map_err(|_| "Member public key has the wrong length".to_string())?;
    let verifying =
        VerifyingKey::from_bytes(&pubkey).map_err(|e| format!("Invalid member public key: {e}"))?;
    let signature_bytes = STANDARD
        .decode(&envelope.signature)
        .map_err(|e| format!("Invalid envelope signature: {e}"))?;
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|e| format!("Invalid envelope signature: {e}"))?;
    let signed = format!(
        "{}:{}:{}",
        envelope.snapshot_id, envelope.manifest_sha256, envelope.created_at_unix
    );
    verifying
        .verify_strict(signed.as_bytes(), &signature)
        .map_err(|_| "Envelope signature does not verify — refusing this snapshot".to_string())
}

// ---------------------------------------------------------------------------
// The trickle ledger
// ---------------------------------------------------------------------------

#[cfg(test)]
fn load_ledger(state: &Path) -> Ledger {
    load_ledger_at(state, now_unix())
}

fn load_ledger_at(state: &Path, now: u64) -> Ledger {
    let path = state.join(LEDGER_FILE);
    let mut ledger: Ledger = crate::state_seal::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    if ledger.day != day_key_for(now) {
        ledger = Ledger {
            day: day_key_for(now),
            sent_bytes: 0,
        };
    }
    ledger
}

fn save_ledger(state: &Path, ledger: &Ledger) -> AppResult<()> {
    let text = serde_json::to_string(ledger)
        .map_err(|e| format!("Could not serialize the backup ledger: {e}"))?;
    write_private_file(&state.join(LEDGER_FILE), text)
}

// ---------------------------------------------------------------------------
// Minimal HTTP/1.1 client (member side) — no new dependencies.
// ---------------------------------------------------------------------------

struct HttpResponse {
    status: u16,
    body: Vec<u8>,
}

fn parse_holder_address(address: &str) -> AppResult<(String, u16)> {
    let stripped = address.strip_prefix("http://").ok_or_else(|| {
        "backup_holder_address must be an http://host:port address in v1".to_string()
    })?;
    let (host, port) = stripped
        .rsplit_once(':')
        .ok_or_else(|| "backup_holder_address must include a port".to_string())?;
    let port: u16 = port
        .trim_end_matches('/')
        .parse()
        .map_err(|_| "backup_holder_address has an invalid port".to_string())?;
    Ok((host.to_string(), port))
}

/// How far a holder request's signed timestamp may stand
/// from the holder's own clock, either way — the house's
/// five-minute freshness idiom (the Kin grant checks, the
/// vault's signed LAN requests).
const HOLDER_FRESHNESS_SECONDS: u64 = 5 * 60;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// The signing key both sides derive from the pairing token
/// without the token ever crossing the wire (F3): the token's
/// SHA-256 — the member computes it from the token it holds,
/// the holder reads the very same digest from its pairings
/// file, where the digest is all it ever stored.
fn holder_signing_key(token: &str) -> [u8; 32] {
    let digest = Sha256::digest(token.as_bytes());
    let mut key = [0_u8; 32];
    key.copy_from_slice(&digest);
    key
}

/// One holder request's signature: HMAC-SHA256 under the
/// signing key over the method, path, timestamp, nonce and
/// the body's SHA-256, one field to a line.
fn holder_signature(
    key: &[u8; 32],
    method: &str,
    path: &str,
    timestamp: u64,
    nonce: &str,
    body: &[u8],
) -> [u8; 32] {
    let mac = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key);
    let message = format!(
        "{method}\n{path}\n{timestamp}\n{nonce}\n{}",
        sha256_hex(body)
    );
    let tag = ring::hmac::sign(&mac, message.as_bytes());
    let mut signature = [0_u8; 32];
    signature.copy_from_slice(tag.as_ref());
    signature
}

fn http_request(
    address: &str,
    method: &str,
    path: &str,
    token: &str,
    body: &[u8],
) -> AppResult<HttpResponse> {
    let (host, port) = parse_holder_address(address)?;
    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| format!("Could not reach the backup holder at {address}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .map_err(|e| format!("Could not configure the holder connection: {e}"))?;
    // The token stays home (F3): the request carries only a
    // timestamp, a fresh nonce, and the signature they sign.
    let timestamp = now_unix();
    let nonce = hex_encode(&random_bytes::<16>());
    let signature = holder_signature(
        &holder_signing_key(token),
        method,
        path,
        timestamp,
        &nonce,
        body,
    );
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nX-Backup-Timestamp: {timestamp}\r\nX-Backup-Nonce: {nonce}\r\nX-Backup-Signature: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        hex_encode(&signature),
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|e| format!("Could not send to the backup holder: {e}"))?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("Could not read the backup holder's reply: {e}"))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "The backup holder sent a malformed reply".to_string())?;
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "The backup holder sent a malformed status line".to_string())?;
    Ok(HttpResponse {
        status,
        body: raw[split + 4..].to_vec(),
    })
}

fn holder_token(base_dir: Option<&Path>) -> AppResult<String> {
    let path = state_dir(base_dir)?.join(HOLDER_TOKEN_FILE);
    let token = crate::state_seal::read_to_string(&path).map_err(|_| {
        "No backup holder is paired. Run `member-backup set-holder <address> <token>` first."
            .to_string()
    })?;
    Ok(token.trim().to_string())
}

pub fn set_holder(base_dir: Option<&Path>, address: &str, token: &str) -> AppResult<()> {
    parse_holder_address(address)?;
    let state = secure_state_dir(base_dir)?;
    write_private_file(&state.join(HOLDER_TOKEN_FILE), token.trim())?;
    // Flip the config switches through the JSON document itself, so the
    // typed loader and this CLI can never disagree about where they live.
    let config_path = state.join("core.json");
    let mut config: serde_json::Value = if config_path.exists() {
        let text = crate::state_seal::read_to_string(&config_path)
            .map_err(|e| format!("Could not read core.json: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("Invalid core.json: {e}"))?
    } else {
        serde_json::json!({})
    };
    config["backup_enabled"] = serde_json::Value::Bool(true);
    config["backup_holder_address"] = serde_json::Value::String(address.to_string());
    let text = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("Could not serialize core.json: {e}"))?;
    write_private_file(&config_path, format!("{text}\n"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Member: a backup run
// ---------------------------------------------------------------------------

pub fn run_backup(base_dir: Option<&Path>) -> AppResult<RunReport> {
    run_backup_at(base_dir, now_unix())
}

/// One backup run, stamped at `now`: the ledger day, the recorded
/// last run, and the next due time all belong to that moment, so
/// the automatic sweep (and its tests) can drive runs at explicit
/// times while the manual road keeps the wall clock.
pub fn run_backup_at(base_dir: Option<&Path>, now: u64) -> AppResult<RunReport> {
    let config = load_core_config(base_dir)?;
    if !config.backup_enabled {
        return Err("Member backup is off. Enable it with `member-backup set-holder` (or set backup_enabled in core.json).".to_string());
    }
    let holder = config
        .backup_holder_address
        .clone()
        .ok_or_else(|| "backup_holder_address is not set in core.json".to_string())?;
    let mbk = load_mbk(base_dir)?
        .ok_or_else(|| "Backup is not set up. Run `member-backup setup` first.".to_string())?;
    let token = holder_token(base_dir)?;
    let state = state_dir(base_dir)?;
    let built = build_snapshot(base_dir, &mbk)?;
    let recovery = load_recovery_envelope(base_dir)?;

    let mut ledger = load_ledger_at(&state, now);
    let limit = config.backup_daily_limit_bytes;
    let mut sent_bytes: u64 = 0;
    let mut chunks_sent = 0_usize;
    let mut deferred: Vec<&BuiltChunk> = Vec::new();

    for chunk in &built.chunks {
        // Chunks the holder already has are skipped and never counted:
        // the trickle meters bytes that actually move.
        let head = http_request(
            &holder,
            "HEAD",
            &format!("/chunks/{}", chunk.id),
            &token,
            &[],
        )?;
        if head.status == 200 {
            continue;
        }
        if head.status != 404 {
            return Err(format!(
                "The backup holder answered {} when asked about a chunk; stopping the run",
                head.status
            ));
        }
        let cost = chunk.blob.len() as u64;
        if ledger.sent_bytes + cost > limit {
            deferred.push(chunk);
            continue;
        }
        let response = http_request(
            &holder,
            "PUT",
            &format!("/chunks/{}", chunk.id),
            &token,
            &chunk.blob,
        )?;
        match response.status {
            200 | 201 => {
                ledger.sent_bytes += cost;
                sent_bytes += cost;
                chunks_sent += 1;
                save_ledger(&state, &ledger)?;
            }
            413 => {
                return Err(
                    "The backup holder reports its quota for you is full; stopping the run"
                        .to_string(),
                );
            }
            status => {
                return Err(format!(
                    "The backup holder refused a chunk with status {status}; stopping the run"
                ));
            }
        }
    }

    let complete = deferred.is_empty();
    if complete {
        // The envelope travels last: a snapshot is only visible to a
        // restore once every chunk it names is already stored.
        let manifest_blob = encrypt_manifest(&mbk, &built.manifest)?;
        let envelope = sign_envelope(base_dir, &built.manifest, &manifest_blob, recovery)?;
        let body = serde_json::to_vec(&envelope)
            .map_err(|e| format!("Could not serialize the snapshot envelope: {e}"))?;
        let response = http_request(
            &holder,
            "PUT",
            &format!("/snapshots/{}", envelope.snapshot_id),
            &token,
            &body,
        )?;
        if response.status != 200 && response.status != 201 {
            return Err(format!(
                "The backup holder refused the snapshot envelope with status {}",
                response.status
            ));
        }
    }

    let report = RunReport {
        snapshot_id: built.manifest.snapshot_id.clone(),
        files: built.manifest.files.len(),
        chunks_total: built.chunks.len(),
        chunks_sent,
        bytes_sent: sent_bytes,
        chunks_deferred: deferred.len(),
        bytes_deferred: deferred.iter().map(|c| c.blob.len() as u64).sum(),
        complete,
    };
    let text = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("Could not serialize the run report: {e}"))?;
    write_private_file(&state.join(LAST_RUN_FILE), format!("{text}\n"))?;
    // Every finished run — manual or swept — moves the automatic
    // schedule: it is the last run, and the next one is due one
    // interval later. An incomplete run is progress, not failure:
    // the holder's copy is simply not current yet, and the next
    // due run resumes where this one stopped (chunks the holder
    // already has are never resent).
    let mut schedule = load_schedule(&state);
    schedule.last_run_at = Some(now);
    schedule.last_outcome = if report.complete {
        "complete".to_string()
    } else {
        "progressing".to_string()
    };
    schedule.last_snapshot_id = Some(report.snapshot_id.clone());
    schedule.holder_copy_current = report.complete;
    schedule.daily_limit_bytes = limit;
    schedule.next_due_at = now + backup_interval_seconds(&config);
    save_schedule(&state, &schedule)?;
    Ok(report)
}

/// The automatic cadence for this Core, from config: daily unless
/// the operator retuned `backup_interval_seconds` (never zero — a
/// zero interval would spin the sweep).
fn backup_interval_seconds(config: &crate::config::CoreConfig) -> u64 {
    if config.backup_interval_seconds == 0 {
        DEFAULT_BACKUP_INTERVAL_SECONDS
    } else {
        config.backup_interval_seconds
    }
}

// ---------------------------------------------------------------------------
// The automatic schedule: per-member state + the sweep
// ---------------------------------------------------------------------------

/// The automatic backup schedule's standing record for the member
/// this Core serves, resting beside the world in
/// `backup-schedule.json` (never backed up itself — it is local
/// bookkeeping, like the ledger). One Core serves one member's
/// world, so one record is the per-member state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSchedule {
    /// When the last automatic-or-manual run finished, if any.
    #[serde(default)]
    pub last_run_at: Option<u64>,
    /// The last run's word: "never", "complete", "progressing"
    /// (the daily cap stopped it; it resumes next run), or
    /// "failed".
    #[serde(default = "default_outcome_never")]
    pub last_outcome: String,
    /// When the next automatic run is due. Zero means due now —
    /// a member who has never run is due at the first sweep.
    #[serde(default)]
    pub next_due_at: u64,
    /// The snapshot the last run built, when one stands.
    #[serde(default)]
    pub last_snapshot_id: Option<String>,
    /// Whether the holder's stored copy is the member's whole
    /// current world (the last run finished whole).
    #[serde(default)]
    pub holder_copy_current: bool,
    /// The daily trickle cap the last run ran under, so the
    /// member's own status road can speak it without config.
    #[serde(default)]
    pub daily_limit_bytes: u64,
}

fn default_outcome_never() -> String {
    "never".to_string()
}

impl Default for BackupSchedule {
    fn default() -> Self {
        BackupSchedule {
            last_run_at: None,
            last_outcome: default_outcome_never(),
            next_due_at: 0,
            last_snapshot_id: None,
            holder_copy_current: false,
            daily_limit_bytes: DEFAULT_DAILY_LIMIT_BYTES,
        }
    }
}

fn load_schedule(state: &Path) -> BackupSchedule {
    crate::state_seal::read_to_string(state.join(SCHEDULE_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_schedule(state: &Path, schedule: &BackupSchedule) -> AppResult<()> {
    let text = serde_json::to_string_pretty(schedule)
        .map_err(|e| format!("Could not serialize the backup schedule: {e}"))?;
    write_private_file(&state.join(SCHEDULE_FILE), format!("{text}\n"))
}

/// The member's own backup standing, as their status road speaks
/// it: when the last run landed, what it said, when the next run
/// is due, how many bytes have trickled out today against the
/// daily cap, and whether the holder's copy is current. It names
/// no one else and carries no key material — counts and times
/// only.
#[derive(Debug, Clone, Serialize)]
pub struct BackupStatus {
    pub member: String,
    pub enabled: bool,
    pub last_run_at: Option<u64>,
    pub last_outcome: String,
    pub next_due_at: u64,
    pub bytes_copied_today: u64,
    pub daily_limit_bytes: u64,
    pub holder_copy_current: bool,
    pub last_snapshot_id: Option<String>,
}

/// The status of the member this Core serves, read at `now`.
pub fn backup_status(base_dir: Option<&Path>, now: u64) -> AppResult<BackupStatus> {
    let config = load_core_config(base_dir)?;
    let state = state_dir(base_dir)?;
    let schedule = load_schedule(&state);
    let ledger = load_ledger_at(&state, now);
    let member = member_name(base_dir).unwrap_or_default();
    // A world whose last recorded run finished whole, with no
    // later run recorded against it, stands current even before
    // the first schedule file exists (pre-sweep manual runs).
    let holder_copy_current = schedule.holder_copy_current
        || (schedule.last_run_at.is_none() && last_run_complete(&state));
    Ok(BackupStatus {
        member,
        enabled: config.backup_enabled,
        last_run_at: schedule.last_run_at,
        last_outcome: schedule.last_outcome.clone(),
        next_due_at: schedule.next_due_at,
        bytes_copied_today: ledger.sent_bytes,
        daily_limit_bytes: config.backup_daily_limit_bytes,
        holder_copy_current,
        last_snapshot_id: schedule.last_snapshot_id.clone(),
    })
}

fn last_run_complete(state: &Path) -> bool {
    crate::state_seal::read_to_string(state.join(LAST_RUN_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|note| note.get("complete").and_then(|v| v.as_bool()))
        .unwrap_or(false)
}

/// One pass of the automatic backup sweep, at `now`: if this
/// Core's member backup is set up (enabled, key made, holder
/// paired) and a run is due, run it — no member action involved.
/// Returns the run's report when a run happened, `None` when the
/// pass had nothing to do (not configured, or not due yet). A run
/// the daily cap cuts short is a report with `complete: false`,
/// not an error: it resumes at the next due pass, and the ledger
/// resets with the new day, so a world bigger than a day's trickle
/// still lands whole over successive days.
pub fn backup_sweep_pass(base_dir: Option<&Path>, now: u64) -> AppResult<Option<RunReport>> {
    let config = load_core_config(base_dir)?;
    if !config.backup_enabled {
        return Ok(None);
    }
    if load_mbk(base_dir)?.is_none() || holder_token(base_dir).is_err() {
        // Not set up yet: the sweep sleeps until the member's
        // one-time setup + pairing exist. Nothing is invented.
        return Ok(None);
    }
    let state = state_dir(base_dir)?;
    let schedule = load_schedule(&state);
    if schedule.last_run_at.is_some() && now < schedule.next_due_at {
        return Ok(None);
    }
    match run_backup_at(base_dir, now) {
        Ok(report) => Ok(Some(report)),
        Err(error) => {
            // A failed run is recorded as failed and retried at
            // the next due time — never silently, never in a spin.
            let mut schedule = load_schedule(&state);
            schedule.last_run_at = Some(now);
            schedule.last_outcome = "failed".to_string();
            schedule.holder_copy_current = false;
            schedule.next_due_at = now + backup_interval_seconds(&config);
            let _ = save_schedule(&state, &schedule);
            Err(error)
        }
    }
}

/// The automatic backup sweep, spawned at boot beside the
/// planner's reminder sweep (the Core's established periodic-work
/// pattern): a tokio interval that asks, every
/// [`BACKUP_SWEEP_SECONDS`], whether this member's backup is due,
/// and runs it in a blocking task when it is (a run is plain
/// file + socket work). When member backup is not enabled in
/// config the sweep is not spawned at all.
pub(crate) fn spawn_backup_sweep(base_dir: Option<PathBuf>) {
    let config = match load_core_config(base_dir.as_deref()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("backup: the sweep could not read config and sleeps: {error}");
            return;
        }
    };
    if !config.backup_enabled {
        println!("backup: member backup is off — the automatic sweep sleeps");
        return;
    }
    println!(
        "backup: the automatic sweep wakes every {BACKUP_SWEEP_SECONDS}s; a run is due every {}s",
        backup_interval_seconds(&config)
    );
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(BACKUP_SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            let dir = base_dir.clone();
            let now = now_unix();
            let outcome =
                tokio::task::spawn_blocking(move || backup_sweep_pass(dir.as_deref(), now)).await;
            match outcome {
                Ok(Ok(Some(report))) => println!(
                    "backup: automatic run {} — {} chunks sent, complete: {}",
                    report.snapshot_id, report.chunks_sent, report.complete
                ),
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    eprintln!("backup: the automatic run failed and retries when next due: {error}")
                }
                Err(error) => eprintln!("backup: the sweep task failed: {error}"),
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Member: restore
// ---------------------------------------------------------------------------

pub fn restore_backup(
    base_dir: Option<&Path>,
    holder: &str,
    token: &str,
    recovery_code: &str,
    force: bool,
) -> AppResult<Manifest> {
    let state = secure_state_dir(base_dir)?;
    let identity_path = state.join("identity.json");
    if identity_path.exists() && !force {
        return Err(
            "This Core already has an identity. Restore with --force only if you mean to replace this world."
                .to_string(),
        );
    }

    let list = http_request(holder, "GET", "/snapshots", token, &[])?;
    if list.status != 200 {
        return Err(format!(
            "The backup holder answered {} when asked for snapshots",
            list.status
        ));
    }
    let ids: Vec<String> = serde_json::from_slice(&list.body)
        .map_err(|e| format!("Invalid snapshot list from the holder: {e}"))?;
    if ids.is_empty() {
        return Err("The backup holder holds no snapshots for you yet".to_string());
    }
    // Snapshot ids are random UUIDs — lexical order says nothing about
    // time. Fetch the (small) envelopes and restore the NEWEST world.
    let mut envelope: Option<SnapshotEnvelope> = None;
    for id in &ids {
        let response = http_request(holder, "GET", &format!("/snapshots/{id}"), token, &[])?;
        if response.status != 200 {
            return Err(format!(
                "The backup holder answered {} when asked for a snapshot",
                response.status
            ));
        }
        let candidate: SnapshotEnvelope = serde_json::from_slice(&response.body)
            .map_err(|e| format!("Invalid snapshot envelope from the holder: {e}"))?;
        if envelope
            .as_ref()
            .is_none_or(|current| candidate.created_at_unix > current.created_at_unix)
        {
            envelope = Some(candidate);
        }
    }
    let envelope = envelope.ok_or_else(|| "No snapshot envelope could be read".to_string())?;
    verify_envelope_signature(&envelope)?;
    if sha256_hex(
        &STANDARD
            .decode(&envelope.manifest)
            .map_err(|e| format!("Invalid manifest encoding in the envelope: {e}"))?,
    ) != envelope.manifest_sha256
    {
        return Err(
            "The snapshot manifest does not match its signed hash — refusing to restore"
                .to_string(),
        );
    }

    let mbk = unwrap_mbk(&envelope.recovery, recovery_code)?;
    let manifest_blob = STANDARD
        .decode(&envelope.manifest)
        .map_err(|e| format!("Invalid manifest encoding in the envelope: {e}"))?;
    let manifest = decrypt_manifest(&mbk, &manifest_blob)?;
    if manifest.snapshot_id != envelope.snapshot_id || manifest.member != envelope.member {
        return Err(
            "The decrypted manifest does not match its envelope — refusing to restore".to_string(),
        );
    }
    // Manifest v1 named top-level files only; v2 names the whole
    // world by relative path. Both read. Anything else is a tongue
    // this Core does not speak.
    if manifest.version != 1 && manifest.version != 2 {
        return Err(format!(
            "This backup speaks manifest version {}, which this Core does not read — refusing to restore",
            manifest.version
        ));
    }

    // Restores are never rate-limited: fetch everything, verify each
    // chunk's content address BEFORE decrypting, then verify each
    // file's plaintext hash after reassembly. Any mismatch refuses the
    // whole restore loudly; nothing is written until all files verify.
    let mut restored: Vec<(String, Vec<u8>)> = Vec::new();
    for file in &manifest.files {
        let mut data = Vec::with_capacity(file.size as usize);
        for chunk_id in &file.chunks {
            let response = http_request(holder, "GET", &format!("/chunks/{chunk_id}"), token, &[])?;
            if response.status != 200 {
                return Err(format!(
                    "The backup holder answered {} when asked for a chunk of {}",
                    response.status, file.name
                ));
            }
            if &sha256_hex(&response.body) != chunk_id {
                return Err(format!(
                    "A stored chunk for {} does not match its content address — the copy is damaged or tampered with. Refusing to restore.",
                    file.name
                ));
            }
            data.extend_from_slice(&decrypt_chunk(&mbk, &response.body)?);
        }
        if data.len() as u64 != file.size || sha256_hex(&data) != file.sha256 {
            return Err(format!(
                "Restored {} does not match the manifest hash — refusing to restore",
                file.name
            ));
        }
        restored.push((file.name.clone(), data));
    }

    // Every name is judged before anything is written — the same
    // nothing-until-all-verified discipline as the chunk hashes.
    for (name, _) in &restored {
        if !safe_relative_path(name) {
            return Err(format!("Manifest names an unsafe file path: {name}"));
        }
    }
    for (name, data) in &restored {
        write_private_file_atomic(&state.join(name), data)?;
    }
    write_private_file(&state.join(BACKUP_KEY_FILE), *mbk)?;
    let recovery_text = serde_json::to_string_pretty(&envelope.recovery)
        .map_err(|e| format!("Could not serialize the recovery envelope: {e}"))?;
    write_private_file(&state.join(RECOVERY_FILE), format!("{recovery_text}\n"))?;
    write_private_file(&state.join(HOLDER_TOKEN_FILE), token)?;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Holder side: pairings, storage, the serve loop
// ---------------------------------------------------------------------------

fn pairings_path(state: &Path) -> PathBuf {
    state.join(PAIRINGS_FILE)
}

fn load_pairings(state: &Path) -> Pairings {
    crate::state_seal::read_to_string(pairings_path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_pairings(state: &Path, pairings: &Pairings) -> AppResult<()> {
    let text = serde_json::to_string_pretty(pairings)
        .map_err(|e| format!("Could not serialize pairings: {e}"))?;
    write_private_file(&pairings_path(state), format!("{text}\n"))
}

/// Issues a pairing token for a member. Returns the token to show once;
/// only its SHA-256 is kept.
pub fn pair_member(base_dir: Option<&Path>, member: &str) -> AppResult<String> {
    let member = sanitize_member(member)?;
    let state = secure_state_dir(base_dir)?;
    let token = base32_encode(&random_bytes::<20>());
    let mut pairings = load_pairings(&state);
    pairings.pairings.retain(|p| p.member != member);
    pairings.pairings.push(Pairing {
        member,
        token_sha256: sha256_hex(token.as_bytes()),
        pubkey: None,
    });
    save_pairings(&state, &pairings)?;
    Ok(token)
}

fn held_member_dir(state: &Path, member: &str) -> PathBuf {
    state.join(HELD_DIR).join(member)
}

fn held_usage(state: &Path, member: &str) -> u64 {
    let chunks = held_member_dir(state, member).join("chunks");
    let mut total = 0_u64;
    if let Ok(entries) = fs::read_dir(&chunks) {
        for entry in entries.flatten() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

pub fn list_held(base_dir: Option<&Path>) -> AppResult<Vec<(String, usize, u64)>> {
    let state = state_dir(base_dir)?;
    let held = state.join(HELD_DIR);
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&held) {
        for entry in entries.flatten() {
            let member = entry.file_name().to_string_lossy().into_owned();
            let snapshots = entry.path().join("snapshots");
            let count = fs::read_dir(&snapshots).map(|d| d.count()).unwrap_or(0);
            out.push((member.clone(), count, held_usage(&state, &member)));
        }
    }
    out.sort();
    Ok(out)
}

struct HolderState {
    state: PathBuf,
    quota: u64,
    /// Signatures already answered inside their freshness
    /// window (F3): a captured request replayed verbatim is
    /// refused, because its signature can only ever be spent
    /// once. The vault's signed-request cache is the shape.
    seen_signatures: Mutex<HashMap<String, u64>>,
}

fn authenticate(state: &Path, token: &str) -> Option<String> {
    let pairings = load_pairings(state);
    let digest = sha256_hex(token.as_bytes());
    pairings
        .pairings
        .iter()
        .find(|p| p.token_sha256 == digest)
        .map(|p| p.member.clone())
}

/// The holder's side of the signed request (F3): the
/// timestamp must stand inside the freshness window, the
/// signature must verify under SOME pairing's stored token
/// digest (that pairing's member is the caller), and the
/// signature must not have been spent before. A request in
/// the old shape — the token itself in a header, no
/// signature — verifies under nothing and is refused: the
/// two sides fail closed across versions, never back to
/// cleartext.
fn authenticate_signed(
    holder: &HolderState,
    method: &str,
    path: &str,
    timestamp: u64,
    nonce: &str,
    signature: &[u8],
    body: &[u8],
) -> Option<String> {
    let now = now_unix();
    if now.abs_diff(timestamp) > HOLDER_FRESHNESS_SECONDS {
        return None;
    }
    let pairings = load_pairings(&holder.state);
    for pairing in &pairings.pairings {
        let Some(key_bytes) = hex_decode(&pairing.token_sha256) else {
            continue;
        };
        let Ok(key_bytes) = <[u8; 32]>::try_from(key_bytes.as_slice()) else {
            continue;
        };
        let mac = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &key_bytes);
        let message = format!(
            "{method}\n{path}\n{timestamp}\n{nonce}\n{}",
            sha256_hex(body)
        );
        if ring::hmac::verify(&mac, message.as_bytes(), signature).is_err() {
            continue;
        }
        let spent = hex_encode(signature);
        let mut seen = holder.seen_signatures.lock().ok()?;
        seen.retain(|_, seen_at| now.abs_diff(*seen_at) <= HOLDER_FRESHNESS_SECONDS);
        if seen.contains_key(&spent) {
            return None;
        }
        seen.insert(spent, timestamp);
        return Some(pairing.member.clone());
    }
    None
}

fn respond(stream: &mut TcpStream, status: u16, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_holder_request(holder: &HolderState, stream: &mut TcpStream) {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 8192];
    let header_end;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(n) => {
                buffer.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = pos;
                    break;
                }
                if buffer.len() > 64 * 1024 {
                    respond(stream, 400, b"headers too large");
                    return;
                }
            }
            Err(_) => return,
        }
    }
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut timestamp = 0_u64;
    let mut nonce = String::new();
    let mut signature = Vec::new();
    let mut content_length = 0_usize;
    for line in lines {
        // Header NAMES are case-insensitive; VALUES are not —
        // the nonce and signature must arrive intact (F3).
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("x-backup-timestamp") {
            timestamp = value.trim().parse().unwrap_or(0);
        } else if name.trim().eq_ignore_ascii_case("x-backup-nonce") {
            nonce = value.trim().to_string();
        } else if name.trim().eq_ignore_ascii_case("x-backup-signature") {
            signature = hex_decode(value.trim()).unwrap_or_default();
        } else if name.trim().eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < content_length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(_) => return,
        }
    }
    body.truncate(content_length);

    let Some(member) =
        authenticate_signed(holder, &method, &path, timestamp, &nonce, &signature, &body)
    else {
        respond(stream, 401, b"unauthorized");
        return;
    };
    let member_dir = held_member_dir(&holder.state, &member);
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();

    match (method.as_str(), segments.as_slice()) {
        ("HEAD", ["chunks", id]) => {
            let exists = member_dir.join("chunks").join(id).exists();
            respond(stream, if exists { 200 } else { 404 }, &[]);
        }
        ("PUT", ["chunks", id]) => {
            if sha256_hex(&body) != *id {
                respond(
                    stream,
                    400,
                    b"chunk body does not match its content address",
                );
                return;
            }
            let path = member_dir.join("chunks").join(id);
            if path.exists() {
                respond(stream, 200, b"already held");
                return;
            }
            if held_usage(&holder.state, &member) + body.len() as u64 > holder.quota {
                respond(stream, 413, b"quota");
                return;
            }
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::write(&path, &body) {
                Ok(()) => respond(stream, 201, b"stored"),
                Err(_) => respond(stream, 500, b"store failed"),
            }
        }
        ("GET", ["chunks", id]) => {
            match crate::state_seal::read(member_dir.join("chunks").join(id)) {
                Ok(bytes) => respond(stream, 200, &bytes),
                Err(_) => respond(stream, 404, b"not held"),
            }
        }
        ("PUT", ["snapshots", id]) => {
            let envelope: SnapshotEnvelope = match serde_json::from_slice(&body) {
                Ok(parsed) => parsed,
                Err(_) => {
                    respond(stream, 400, b"invalid envelope");
                    return;
                }
            };
            if envelope.member != member || envelope.snapshot_id.as_str() != *id {
                respond(stream, 400, b"envelope does not match the pairing");
                return;
            }
            if let Err(error) = verify_envelope_signature(&envelope) {
                respond(stream, 400, error.as_bytes());
                return;
            }
            // Pin the member's key on first sight; a different key later
            // is refused — the holder's one real security job.
            let mut pairings = load_pairings(&holder.state);
            if let Some(pairing) = pairings.pairings.iter_mut().find(|p| p.member == member) {
                match &pairing.pubkey {
                    Some(pinned) if *pinned != envelope.member_pubkey => {
                        respond(stream, 409, b"member key changed; refusing");
                        return;
                    }
                    None => {
                        pairing.pubkey = Some(envelope.member_pubkey.clone());
                        let _ = save_pairings(&holder.state, &pairings);
                    }
                    _ => {}
                }
            }
            let dir = member_dir.join("snapshots");
            let _ = fs::create_dir_all(&dir);
            match fs::write(dir.join(format!("{id}.json")), &body) {
                Ok(()) => respond(stream, 201, b"stored"),
                Err(_) => respond(stream, 500, b"store failed"),
            }
        }
        ("GET", ["snapshots"]) => {
            let dir = member_dir.join("snapshots");
            let mut ids: Vec<String> = Vec::new();
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if let Some(id) = name.strip_suffix(".json") {
                        ids.push(id.to_string());
                    }
                }
            }
            ids.sort();
            let body = serde_json::to_vec(&ids).unwrap_or_default();
            respond(stream, 200, &body);
        }
        ("PUT", ["market", contract, "chunks", id]) => {
            // The Fair's intake: the contract's own quota and
            // namespace, never the gift's (see put_market_chunk).
            match put_market_chunk(Some(&holder.state), contract, id, &body) {
                Ok(201) => respond(stream, 201, b"stored"),
                Ok(200) => respond(stream, 200, b"already held"),
                Ok(400) => respond(
                    stream,
                    400,
                    b"chunk body does not match its content address",
                ),
                Ok(404) => respond(stream, 404, b"no such market contract on this holder"),
                Ok(413) => respond(stream, 413, b"contract quota"),
                Ok(status) => respond(stream, status, b"market store refused"),
                Err(_) => respond(stream, 500, b"store failed"),
            }
        }
        ("GET", ["market", contract, "chunks", id]) => {
            match read_market_chunk_by_id(Some(&holder.state), contract, id) {
                Some(bytes) => respond(stream, 200, &bytes),
                None => respond(stream, 404, b"not held"),
            }
        }
        ("POST", ["market", contract, "challenge"]) => {
            // §2.3: the answer is ONLY the hash, never bytes.
            let parsed: serde_json::Value = match serde_json::from_slice(&body) {
                Ok(parsed) => parsed,
                Err(_) => {
                    respond(stream, 400, b"invalid challenge");
                    return;
                }
            };
            let chunk_index = parsed.get("chunk_index").and_then(|v| v.as_u64());
            let nonce = parsed.get("nonce").and_then(|v| v.as_str());
            match (chunk_index, nonce) {
                (Some(index), Some(nonce)) => {
                    match answer_market_challenge(Some(&holder.state), contract, index, nonce) {
                        Some(hash) => {
                            let body = serde_json::to_vec(&serde_json::json!({ "hash": hash }))
                                .unwrap_or_default();
                            respond(stream, 200, &body);
                        }
                        None => respond(stream, 404, b"not held"),
                    }
                }
                _ => respond(stream, 400, b"invalid challenge"),
            }
        }
        ("GET", ["snapshots", id]) => {
            match crate::state_seal::read(member_dir.join("snapshots").join(format!("{id}.json"))) {
                Ok(bytes) => respond(stream, 200, &bytes),
                Err(_) => respond(stream, 404, b"not held"),
            }
        }
        _ => respond(stream, 404, b"unknown route"),
    }
}

/// Runs the holder listener until killed. Off unless the operator runs
/// it with `backup_holder_enabled` set — checked by the caller.
pub fn serve_holder(base_dir: Option<&Path>) -> AppResult<()> {
    let config = load_core_config(base_dir)?;
    if !config.backup_holder_enabled {
        return Err(
            "Holding backups is off. Set backup_holder_enabled in core.json to serve.".to_string(),
        );
    }
    let state = secure_state_dir(base_dir)?;
    let holder = HolderState {
        state,
        quota: config.backup_quota_bytes_per_member,
        seen_signatures: Mutex::new(HashMap::new()),
    };
    let listener = TcpListener::bind(("0.0.0.0", config.backup_holder_port))
        .map_err(|e| format!("Could not bind the backup holder port: {e}"))?;
    println!(
        "Holding member backups on port {} (quota {} bytes per member)",
        config.backup_holder_port, holder.quota
    );
    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let holder_ref = &holder;
                handle_holder_request(holder_ref, &mut stream);
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Market holding (the Fair, Slice S1): contract-scoped shelves
// ---------------------------------------------------------------------------
//
// The market destination class (§2.1/§2.2): intake under
// `held-market/<contract-id>/`, with the contract's quota
// enforced separately from the gift quota. The gift shelf
// (`held-backups/`, per-member quota) is untouched by every
// function here, and a market write can never land in the gift
// namespace: the two roots are different directories and the
// market paths are built only from the market root.
//
// Per-contract quotas rest in `market-quotas.json` (0600) in
// the holder's state dir: contract id -> {quota_bytes,
// expedited}. The Core sets an entry when a contract is
// accepted (and flags it expedited during the §2.5 exit
// ceremony, when the quitter's node honours the expedited
// exit trickle — market intake is never trickle-capped on the
// holder side, and the flag stands on the record so the
// ceremony is honoured in the open).
//
// Authentication is the backup holder's own: the signed
// request of the gift roads (F3) — the pairing token itself
// never crosses the wire.

const MARKET_DIR: &str = "held-market";
const MARKET_QUOTAS_FILE: &str = "market-quotas.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketQuota {
    pub quota_bytes: u64,
    #[serde(default)]
    pub expedited: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct MarketQuotas {
    #[serde(default)]
    quotas: std::collections::BTreeMap<String, MarketQuota>,
}

fn sanitize_contract_id(contract_id: &str) -> AppResult<String> {
    if contract_id.is_empty()
        || !contract_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!(
            "Invalid contract id for market storage: {contract_id:?}"
        ));
    }
    Ok(contract_id.to_string())
}

/// The market shelf directory for one contract.
pub fn market_contract_dir(state: &Path, contract_id: &str) -> PathBuf {
    state.join(MARKET_DIR).join(contract_id)
}

fn market_quotas_path(state: &Path) -> PathBuf {
    state.join(MARKET_QUOTAS_FILE)
}

fn load_market_quotas(state: &Path) -> MarketQuotas {
    crate::state_seal::read_to_string(market_quotas_path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_market_quotas(state: &Path, quotas: &MarketQuotas) -> AppResult<()> {
    let text = serde_json::to_string_pretty(quotas)
        .map_err(|e| format!("Could not serialize market quotas: {e}"))?;
    write_private_file(&market_quotas_path(state), format!("{text}\n"))
}

/// Set (or replace) a contract's market quota on this holder.
/// Called by the Core when a contract is accepted; the lab
/// calls it directly. `expedited` marks the §2.5 ceremony
/// window for this contract.
pub fn set_market_quota(
    base_dir: Option<&Path>,
    contract_id: &str,
    quota_bytes: u64,
    expedited: bool,
) -> AppResult<()> {
    let contract_id = sanitize_contract_id(contract_id)?;
    let state = secure_state_dir(base_dir)?;
    let mut quotas = load_market_quotas(&state);
    quotas.quotas.insert(
        contract_id,
        MarketQuota {
            quota_bytes,
            expedited,
        },
    );
    save_market_quotas(&state, &quotas)
}

/// A contract's standing market quota on this holder, if any.
pub fn market_quota(base_dir: Option<&Path>, contract_id: &str) -> Option<MarketQuota> {
    let state = state_dir(base_dir).ok()?;
    load_market_quotas(&state).quotas.get(contract_id).cloned()
}

/// Bytes this holder currently holds for one contract.
pub fn market_held_usage(base_dir: Option<&Path>, contract_id: &str) -> u64 {
    let Ok(state) = state_dir(base_dir) else {
        return 0;
    };
    let chunks = market_contract_dir(&state, contract_id).join("chunks");
    let mut total = 0_u64;
    if let Ok(entries) = fs::read_dir(&chunks) {
        for entry in entries.flatten() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

fn market_index_path(state: &Path, contract_id: &str) -> PathBuf {
    market_contract_dir(state, contract_id).join("index.json")
}

fn load_market_index(state: &Path, contract_id: &str) -> Vec<String> {
    crate::state_seal::read_to_string(market_index_path(state, contract_id))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_market_index(state: &Path, contract_id: &str, index: &[String]) -> AppResult<()> {
    let text = serde_json::to_string_pretty(index)
        .map_err(|e| format!("Could not serialize market index: {e}"))?;
    write_private_file(&market_index_path(state, contract_id), format!("{text}\n"))
}

/// Store one sealed chunk on a contract's market shelf,
/// enforcing the CONTRACT's quota — never the gift quota, and
/// never the gift namespace. The chunk's content address is
/// its SHA-256, as on the gift shelf. Returns the HTTP-shaped
/// status the holder service answers with.
pub fn put_market_chunk(
    base_dir: Option<&Path>,
    contract_id: &str,
    chunk_id: &str,
    body: &[u8],
) -> AppResult<u16> {
    let contract_id = sanitize_contract_id(contract_id)?;
    let state = state_dir(base_dir)?;
    if sha256_hex(body) != chunk_id {
        return Ok(400);
    }
    let Some(quota) = load_market_quotas(&state).quotas.get(&contract_id).cloned() else {
        return Ok(404);
    };
    let path = market_contract_dir(&state, &contract_id)
        .join("chunks")
        .join(chunk_id);
    if path.exists() {
        return Ok(200);
    }
    if market_held_usage(base_dir, &contract_id) + body.len() as u64 > quota.quota_bytes {
        return Ok(413);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    fs::write(&path, body).map_err(|e| format!("Could not store a market chunk: {e}"))?;
    let mut index = load_market_index(&state, &contract_id);
    if !index.iter().any(|id| id == chunk_id) {
        index.push(chunk_id.to_string());
        save_market_index(&state, &contract_id, &index)?;
    }
    Ok(201)
}

/// Read one sealed chunk from a contract's market shelf by
/// its content address.
pub fn read_market_chunk_by_id(
    base_dir: Option<&Path>,
    contract_id: &str,
    chunk_id: &str,
) -> Option<Vec<u8>> {
    let state = state_dir(base_dir).ok()?;
    crate::state_seal::read(
        market_contract_dir(&state, contract_id)
            .join("chunks")
            .join(chunk_id),
    )
    .ok()
}

/// Answer a proof-of-storage challenge (§2.3) from this
/// holder's market shelf: for the contract's chunk at
/// `chunk_index` (the holder's arrival index of sealed chunk
/// ids — hashes only), return H(chunk_bytes ‖ nonce) as hex.
/// The road answers ONLY the hash, never bytes. `None` when
/// the chunk is not held.
pub fn answer_market_challenge(
    base_dir: Option<&Path>,
    contract_id: &str,
    chunk_index: u64,
    nonce: &str,
) -> Option<String> {
    let state = state_dir(base_dir).ok()?;
    let index = load_market_index(&state, contract_id);
    let chunk_id = index.get(chunk_index as usize)?;
    let bytes = read_market_chunk_by_id(base_dir, contract_id, chunk_id)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hasher.update(nonce.as_bytes());
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Authenticate a backup pairing token against this holder's
/// pairings — the node-to-node credential the challenge road
/// carries, the same check the gift roads run.
pub fn authenticate_token(base_dir: Option<&Path>, token: &str) -> Option<String> {
    let state = state_dir(base_dir).ok()?;
    authenticate(&state, token)
}

/// The buyer's side: send one sealed chunk to a market
/// destination — the existing backup client with the contract
/// id attached (the holder address + pairing token shape is
/// the gift's own).
pub fn send_market_chunk(
    address: &str,
    token: &str,
    contract_id: &str,
    body: &[u8],
) -> AppResult<u16> {
    let contract_id = sanitize_contract_id(contract_id)?;
    let chunk_id = sha256_hex(body);
    let response = http_request(
        address,
        "PUT",
        &format!("/market/{contract_id}/chunks/{chunk_id}"),
        token,
        body,
    )?;
    Ok(response.status)
}

/// The buyer's side: challenge a holder's node (§2.3) —
/// {contract, chunk_index, nonce} out, the hash answer back.
/// `Ok(None)` when the holder does not hold that chunk.
pub fn market_challenge(
    address: &str,
    token: &str,
    contract_id: &str,
    chunk_index: u64,
    nonce: &str,
) -> AppResult<Option<String>> {
    let contract_id = sanitize_contract_id(contract_id)?;
    let body = serde_json::to_vec(&serde_json::json!({
        "contract": contract_id,
        "chunk_index": chunk_index,
        "nonce": nonce,
    }))
    .map_err(|e| format!("Could not serialize a challenge: {e}"))?;
    let response = http_request(
        address,
        "POST",
        &format!("/market/{contract_id}/challenge"),
        token,
        &body,
    )?;
    if response.status == 404 {
        return Ok(None);
    }
    if response.status != 200 {
        return Err(format!(
            "The market holder answered {} to a challenge; counting it missed",
            response.status
        ));
    }
    let parsed: serde_json::Value = serde_json::from_slice(&response.body)
        .map_err(|e| format!("The market holder's challenge answer was not readable: {e}"))?;
    Ok(parsed
        .get("hash")
        .and_then(|hash| hash.as_str())
        .map(|hash| hash.to_string()))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_code_round_trips() {
        let raw = random_bytes::<20>();
        let code = recovery_code_display(&raw);
        let decoded = base32_decode(&code).expect("decode");
        // 20 bytes -> 32 base32 chars, no padding loss.
        assert_eq!(decoded, raw.to_vec());
    }

    #[test]
    fn wrapped_key_opens_only_with_the_code() {
        let mbk = random_bytes::<32>();
        let salt = random_bytes::<16>();
        let envelope = wrap_mbk(&mbk, "0123-4567-89AB-CDEF", &salt).expect("wrap");
        let opened = unwrap_mbk(&envelope, "0123-4567-89AB-CDEF").expect("unwrap");
        assert_eq!(&*opened, &mbk);
        assert!(unwrap_mbk(&envelope, "wrong-code").is_err());
    }

    #[test]
    fn chunks_are_deterministic_and_tamper_evident() {
        let mbk = random_bytes::<32>();
        let plain = b"the antechamber holds three seeds";
        let sha = sha256_hex(plain);
        let (id1, blob1) = encrypt_chunk(&mbk, &sha, 0, plain).expect("encrypt");
        let (id2, blob2) = encrypt_chunk(&mbk, &sha, 0, plain).expect("encrypt again");
        assert_eq!(id1, id2, "same plaintext chunk must dedup");
        assert_eq!(blob1, blob2);
        assert_eq!(sha256_hex(&blob1), id1);
        let back = decrypt_chunk(&mbk, &blob1).expect("decrypt");
        assert_eq!(back, plain.to_vec());
        let mut tampered = blob1.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert_ne!(sha256_hex(&tampered), id1);
        assert!(decrypt_chunk(&mbk, &tampered).is_err());
    }

    #[test]
    fn manifest_round_trips_under_the_mbk() {
        let mbk = random_bytes::<32>();
        let manifest = Manifest {
            version: 1,
            member: "dame".to_string(),
            snapshot_id: "snap-1".to_string(),
            created_at_unix: 42,
            files: vec![ManifestFile {
                name: "seeds.json".to_string(),
                size: 3,
                sha256: sha256_hex(b"abc"),
                chunks: vec!["deadbeef".to_string()],
            }],
        };
        let blob = encrypt_manifest(&mbk, &manifest).expect("encrypt manifest");
        let back = decrypt_manifest(&mbk, &blob).expect("decrypt manifest");
        assert_eq!(back.files[0].name, "seeds.json");
        let other = random_bytes::<32>();
        assert!(decrypt_manifest(&other, &blob).is_err());
    }

    #[test]
    fn the_walk_takes_the_whole_world_but_never_the_held_boxes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = dir.path();
        let put = |relative: &str| {
            let path = state.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        };
        put("accounts.json");
        put("talk-media/note-one.m4a");
        put("talk-media/clips/note-two.ogg");
        put("videos/intro.mp4");
        // Another member's sealed boxes: held, never a source.
        put("held-backups/dame/chunks/deadbeef");
        // Hidden entries never travel, at any depth.
        put(".hidden");
        put("talk-media/.hidden-note");
        // The never-travel files stay home.
        put(BACKUP_KEY_FILE);
        put(LEDGER_FILE);
        put("door-credential");

        let names = member_world_files(state).expect("walk");
        assert_eq!(
            names,
            vec![
                "accounts.json".to_string(),
                "talk-media/clips/note-two.ogg".to_string(),
                "talk-media/note-one.m4a".to_string(),
                "videos/intro.mp4".to_string(),
            ]
        );
    }

    #[test]
    fn restore_paths_are_judged_strictly() {
        for good in ["accounts.json", "talk-media/note.m4a", "a/b/c.txt"] {
            assert!(safe_relative_path(good), "should accept {good}");
        }
        for bad in [
            "",
            "/absolute",
            "..",
            "../up",
            "a/../b",
            "a/./b",
            "a//b",
            "a/",
            ".hidden",
            "a/.hidden",
            "a\\b",
            "talk-media/../../escape",
        ] {
            assert!(!safe_relative_path(bad), "should refuse {bad}");
        }
    }

    #[test]
    fn ledger_resets_on_a_new_day() {
        let dir = tempfile::tempdir().expect("tempdir");
        let stale = Ledger {
            day: "1".to_string(),
            sent_bytes: 999,
        };
        save_ledger(dir.path(), &stale).expect("save");
        let loaded = load_ledger(dir.path());
        assert_eq!(loaded.sent_bytes, 0);
        assert_eq!(loaded.day, today_key());
    }

    #[test]
    fn member_name_comes_from_config_when_set() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = dir.path();
        fs::write(
            state.join("core.json"),
            "{\"backup_member_name\": \"knight\"}",
        )
        .expect("write config");
        assert_eq!(member_name(Some(state)).expect("name"), "knight");
    }

    #[test]
    fn member_name_falls_back_to_the_node_identity() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = dir.path();
        let identity = identity::load_identity(Some(state)).expect("identity");
        assert_eq!(member_name(Some(state)).expect("name"), identity.identity);
    }

    // ----- the holder's signed requests (security audit F3) -----

    /// A standing lab holder on its own port, paired for one
    /// lab member. Returns (state dir, address, token, port);
    /// the dir must outlive the test.
    fn stand_lab_holder(member: &str) -> (tempfile::TempDir, String, String, u16) {
        let dir = tempfile::tempdir().expect("holder tempdir");
        let token = pair_member(Some(dir.path()), member).expect("pair member");
        let listener = TcpListener::bind("127.0.0.1:0").expect("probe bind");
        let port = listener.local_addr().expect("probe addr").port();
        drop(listener);
        let config = serde_json::json!({
            "backup_holder_enabled": true,
            "backup_holder_port": port,
            "backup_quota_bytes_per_member": 20 * 1024 * 1024 * 1024u64,
        });
        fs::write(dir.path().join("core.json"), config.to_string()).expect("holder config");
        let serve_path = dir.path().to_path_buf();
        std::thread::spawn(move || {
            let _ = serve_holder(Some(&serve_path));
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the holder never woke"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        (dir, format!("http://127.0.0.1:{port}"), token, port)
    }

    /// Sends raw request bytes to the holder and returns the
    /// status it answered — the wire exactly as written, so a
    /// test can replay a captured request byte for byte.
    fn raw_holder_status(port: u16, request: &[u8]) -> u16 {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect holder");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        stream.write_all(request).expect("send request");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read reply");
        let head = String::from_utf8_lossy(&raw).into_owned();
        head.split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok())
            .expect("status line")
    }

    /// One signed holder request, built the way the member
    /// side builds it — at a timestamp the caller chooses, so
    /// a stale request can be made on purpose.
    fn signed_holder_request(
        token: &str,
        method: &str,
        path: &str,
        timestamp: u64,
        nonce: &str,
        body: &[u8],
    ) -> Vec<u8> {
        let signature = holder_signature(
            &holder_signing_key(token),
            method,
            path,
            timestamp,
            nonce,
            body,
        );
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Backup-Timestamp: {timestamp}\r\nX-Backup-Nonce: {nonce}\r\nX-Backup-Signature: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            hex_encode(&signature),
            body.len()
        )
        .into_bytes();
        request.extend_from_slice(body);
        request
    }

    #[test]
    fn holder_refuses_the_old_cleartext_token_request() {
        let (_dir, _address, token, port) = stand_lab_holder("labmember");
        // The pre-F3 shape: the pairing token itself in a
        // header. It is the genuine token — and it must still
        // be refused, because the token no longer crosses.
        let request = format!(
            "GET /snapshots HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Backup-Token: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(raw_holder_status(port, request.as_bytes()), 401);
        // No credential at all is refused the same way.
        let request = "GET /snapshots HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        assert_eq!(raw_holder_status(port, request.as_bytes()), 401);
    }

    #[test]
    fn holder_answers_the_signed_request_and_refuses_replay_stale_and_wrong_key() {
        let (_dir, address, token, port) = stand_lab_holder("labmember");

        // The real member side: its signed requests succeed —
        // an empty snapshot list first, then a chunk round trip.
        let list = http_request(&address, "GET", "/snapshots", &token, &[]).expect("signed list");
        assert_eq!(list.status, 200);
        assert_eq!(list.body, b"[]");
        let blob = b"sealed chunk bytes".to_vec();
        let chunk_id = sha256_hex(&blob);
        let put = http_request(
            &address,
            "PUT",
            &format!("/chunks/{chunk_id}"),
            &token,
            &blob,
        )
        .expect("signed put");
        assert_eq!(put.status, 201);
        let got = http_request(&address, "GET", &format!("/chunks/{chunk_id}"), &token, &[])
            .expect("signed get");
        assert_eq!(got.status, 200);
        assert_eq!(got.body, blob);

        // A captured request, replayed byte for byte inside
        // its own freshness window, is refused: its signature
        // was already spent.
        let captured =
            signed_holder_request(&token, "GET", "/snapshots", now_unix(), "nonce-replay", &[]);
        assert_eq!(raw_holder_status(port, &captured), 200);
        assert_eq!(
            raw_holder_status(port, &captured),
            401,
            "a replay must refuse"
        );

        // A correctly signed request whose timestamp stands
        // outside the window is refused as stale.
        let stale = signed_holder_request(
            &token,
            "GET",
            "/snapshots",
            now_unix() - HOLDER_FRESHNESS_SECONDS - 60,
            "nonce-stale",
            &[],
        );
        assert_eq!(
            raw_holder_status(port, &stale),
            401,
            "a stale request must refuse"
        );

        // A signature under the wrong token is refused.
        let wrong = signed_holder_request(
            "WRONGTOKENWRONGTOKEN",
            "GET",
            "/snapshots",
            now_unix(),
            "nonce-wrong",
            &[],
        );
        assert_eq!(
            raw_holder_status(port, &wrong),
            401,
            "a wrong key must refuse"
        );
    }
}
