//! THE KIT WALL — the Forge's store shelf (KIT-WALL.md §4.3,
//! §5, §8 slice W1): the kits that stand on this node's Wall,
//! each with its LABEL — the maker's plain-words sheet of what
//! the kit does, what it asks, where it talks, and what it
//! keeps.
//!
//! Storage follows the planner/houses idiom: the Wall rests in
//! `wall.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper). Three things rest in it:
//!
//! - `kits`: the published kit entries, in publish order.
//!   Re-publishing an id replaces its entry — but never
//!   silently: the log below keeps every publish.
//! - `publish_log`: append-only [{kit, version, at,
//!   entry_hash}]. Each entry_hash chains the one before it:
//!   sha256(prev_hash ‖ canonical entry json). The store's
//!   `index_hash` is the last entry_hash, or the sha256 of
//!   empty for a fresh store — the signed-index discipline of
//!   KIT-WALL.md §3/§5.1 in the small: a shelf whose history
//!   cannot be quietly rewritten.
//! - `installed`: per-member, the kits that member holds. A
//!   member with NO record holds everything that stands —
//!   the kingdom's own rooms arrive installed, and taking one
//!   off is the member's act, recorded when they make it.
//!
//! Publishing is the `forge publish` tool's act (see
//! [`publish_recipe`]): it validates the LABEL in plain words,
//! checks the LABEL's permissions against the app's real
//! manifest when the recipe names one (a LABEL may not claim
//! what the app does not hold), fingerprints the source, and
//! stamps the tier itself — the tier words never come from a
//! recipe.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

pub const WALL_FILE: &str = "wall.json";

/// The one tier W1 knows (KIT-WALL.md §8): the kingdom's kits
/// list as Developer-Signed under the maker's key until the
/// reproducible-build rig exists. Stamped by the tool, never
/// read from a recipe.
pub const TIER: &str = "developer-signed";
pub const TIER_WORDS: &str = "Developer-signed. The maker built and signed this kit. The kingdom did not rebuild it, and does not say the kit matches its source.";

/// Files larger than this are skipped by the fingerprint walk,
/// with a printed note (a region pack is not source).
pub const FINGERPRINT_FILE_CAP: u64 = 16 * 1024 * 1024;

pub fn no_such_kit() -> String {
    "No kit by that name stands on the Wall.".to_string()
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// The hash a fresh store's chain starts from: sha256 of empty.
pub fn empty_hash() -> String {
    sha256_hex(&[])
}

/// One permission on a LABEL: its plain name, what it is for,
/// and — publish-time validation data only — the Android
/// permission it stands for. The `android` word never rides
/// the Wall road's answer (see [`kit_json`]).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KitPermission {
    pub name: String,
    #[serde(rename = "for")]
    pub purpose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android: Option<String>,
}

/// A kit's LABEL (KIT-WALL.md §4.3): what it does, what it
/// asks, where it talks, what it keeps, its updates promise,
/// and what uninstall takes.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KitLabel {
    pub does: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<KitPermission>,
    pub talks: String,
    pub keeps: String,
    pub updates: String,
    pub uninstall: String,
}

/// Where a kit binds on the butterfly: a space of its own, the
/// Channels door, or the Kart board (which lives inside Play).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KitBinding {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<u32>,
}

/// Where a kit's source stands: the recipe repo's head, when
/// the recipe lives in a repo, and the fingerprint of the
/// included source (see [`fingerprint_source`]).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KitSource {
    pub recipe_repo_head: Option<String>,
    pub fingerprint: String,
}

/// One kit as it stands on the Wall — the exact wire shape of
/// the Wall road's entries, minus the LABEL permissions'
/// server-side `android` words.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KitEntry {
    pub id: String,
    pub name: String,
    pub one_word: String,
    pub sigil: String,
    pub version: String,
    pub maker: String,
    pub tier: String,
    pub tier_words: String,
    pub open: bool,
    pub price: String,
    pub binding: KitBinding,
    pub label: KitLabel,
    pub source: KitSource,
    pub published_at: u64,
}

/// One line of the publish log: a publish happened, and its
/// hash chains the line before it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PublishLogEntry {
    pub kit: String,
    pub version: String,
    pub at: u64,
    pub entry_hash: String,
}

#[derive(Default, Deserialize, Serialize)]
struct WallData {
    #[serde(default)]
    kits: Vec<KitEntry>,
    #[serde(default)]
    publish_log: Vec<PublishLogEntry>,
    #[serde(default)]
    installed: BTreeMap<String, Vec<String>>,
}

/// A kit entry as the Wall road shows it: the standing entry
/// with the LABEL permissions' `android` words stripped —
/// those are publish-time validation data, not shelf words.
pub fn kit_json(entry: &KitEntry) -> Value {
    let mut value = serde_json::to_value(entry).unwrap_or(Value::Null);
    if let Some(permissions) = value
        .get_mut("label")
        .and_then(|label| label.get_mut("permissions"))
        .and_then(|permissions| permissions.as_array_mut())
    {
        for permission in permissions {
            if let Some(object) = permission.as_object_mut() {
                object.remove("android");
            }
        }
    }
    value
}

/// The LABEL law, checked at publish (KIT-WALL.md §4.2/§4.3):
/// plain refusals, in plain words. A permission with no
/// purpose is an automatic refusal — the LABEL exists so a
/// member can read what each ask is for.
pub fn validate_entry(entry: &KitEntry) -> AppResult<()> {
    for (field, value) in [
        ("id", &entry.id),
        ("name", &entry.name),
        ("one_word", &entry.one_word),
        ("sigil", &entry.sigil),
        ("version", &entry.version),
        ("maker", &entry.maker),
    ] {
        if value.trim().is_empty() {
            return Err(format!("A kit's {field} may not be empty."));
        }
    }
    if entry.price.trim().is_empty() {
        return Err("A kit's price may not be empty. A free kit says Free.".to_string());
    }
    let label = &entry.label;
    if label.does.is_empty() || label.does.len() > 3 {
        return Err("A LABEL says what a kit does in one to three lines.".to_string());
    }
    if label.does.iter().any(|line| line.trim().is_empty()) {
        return Err("A LABEL's lines may not be empty.".to_string());
    }
    for permission in &label.permissions {
        if permission.name.trim().is_empty() {
            return Err("Every permission on a LABEL has a name.".to_string());
        }
        if permission.purpose.trim().is_empty() {
            return Err(format!(
                "The permission \"{}\" has no purpose on its LABEL. Every permission says what it is for.",
                permission.name
            ));
        }
    }
    for (field, value) in [
        ("talks", &label.talks),
        ("keeps", &label.keeps),
        ("updates", &label.updates),
        ("uninstall", &label.uninstall),
    ] {
        if value.trim().is_empty() {
            return Err(format!("A LABEL's {field} line may not be empty."));
        }
    }
    match entry.binding.kind.as_str() {
        "space" => match entry.binding.space {
            Some(space) if (1..=32).contains(&space) => {}
            _ => {
                return Err("A space binding names a space from 1 to 32.".to_string());
            }
        },
        "channels-door" | "kart-board" => {}
        other => {
            return Err(format!(
                "A kit binds as a space, the channels-door, or the kart-board — not \"{other}\"."
            ));
        }
    }
    Ok(())
}

/// The manifest check (KIT-WALL.md §4.2: a LABEL may not claim
/// what the app does not hold): every permission that names an
/// Android permission must find that name in the manifest's
/// text. Factored out of the publish walk so the law is
/// testable on its own.
pub fn check_manifest(label: &KitLabel, manifest_text: &str) -> AppResult<()> {
    for permission in &label.permissions {
        if let Some(android) = &permission.android
            && !manifest_text.contains(android.as_str())
        {
            return Err(format!(
                "The LABEL names a permission the app does not hold: {android}."
            ));
        }
    }
    Ok(())
}

/// File-backed store for the Wall: one snapshot file, the
/// planner's discipline.
pub struct WallStore {
    path: PathBuf,
    inner: Mutex<WallData>,
}

pub fn load_wall_store(base_dir: Option<&Path>) -> AppResult<WallStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    WallStore::load_from_path(dir.join(WALL_FILE))
}

impl WallStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: WallData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the wall store: {error}"))?
        } else {
            WallData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &WallData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the wall store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// The standing kits, in publish order.
    pub fn kits(&self) -> AppResult<Vec<KitEntry>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        Ok(data.kits.clone())
    }

    /// The publish log, oldest first — every publish that ever
    /// stood, replacements included.
    pub fn publish_log(&self) -> AppResult<Vec<PublishLogEntry>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        Ok(data.publish_log.clone())
    }

    /// The chain's head: the last publish's hash, or the
    /// sha256 of empty when nothing has ever been published.
    pub fn index_hash(&self) -> AppResult<String> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        Ok(data
            .publish_log
            .last()
            .map(|entry| entry.entry_hash.clone())
            .unwrap_or_else(empty_hash))
    }

    /// Publish a kit: validate its LABEL, upsert its entry
    /// (a standing id is replaced in its place), and append
    /// the chained log line. Replacement is never silent —
    /// the log keeps every publish.
    pub fn publish(&self, entry: KitEntry, now: u64) -> AppResult<KitEntry> {
        validate_entry(&entry)?;
        let mut entry = entry;
        entry.published_at = now;
        let canonical = serde_json::to_string(&entry)
            .map_err(|error| format!("Could not serialize the kit entry: {error}"))?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        let prev_hash = data
            .publish_log
            .last()
            .map(|line| line.entry_hash.clone())
            .unwrap_or_else(empty_hash);
        let mut hasher = Sha256::new();
        hasher.update(prev_hash.as_bytes());
        hasher.update(canonical.as_bytes());
        let entry_hash = sha256_hex(&hasher.finalize());
        if let Some(standing) = data.kits.iter_mut().find(|kit| kit.id == entry.id) {
            *standing = entry.clone();
        } else {
            data.kits.push(entry.clone());
        }
        data.publish_log.push(PublishLogEntry {
            kit: entry.id.clone(),
            version: entry.version.clone(),
            at: now,
            entry_hash,
        });
        self.save(&data)?;
        Ok(entry)
    }

    /// The kits a member holds. No record means the member
    /// holds everything that stands — the default is the
    /// whole shelf.
    pub fn installed_for(&self, member: &str) -> AppResult<Vec<String>> {
        let member = member.trim().to_lowercase();
        let data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        Ok(match data.installed.get(&member) {
            Some(ids) => ids.clone(),
            None => data.kits.iter().map(|kit| kit.id.clone()).collect(),
        })
    }

    /// Take a kit. Idempotent: taking a kit already held
    /// answers the standing set, unchanged.
    pub fn install(&self, member: &str, kit_id: &str) -> AppResult<Vec<String>> {
        let member = member.trim().to_lowercase();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        if !data.kits.iter().any(|kit| kit.id == kit_id) {
            return Err(no_such_kit());
        }
        let mut held: Vec<String> = match data.installed.get(&member) {
            Some(ids) => ids.clone(),
            None => data.kits.iter().map(|kit| kit.id.clone()).collect(),
        };
        if !held.iter().any(|id| id == kit_id) {
            held.push(kit_id.to_string());
        }
        data.installed.insert(member, held.clone());
        self.save(&data)?;
        Ok(held)
    }

    /// Set a kit down. Idempotent: setting down a kit not held
    /// answers the standing set, unchanged. An unknown kit id
    /// is the one refusal — the same sentence as everywhere.
    pub fn remove(&self, member: &str, kit_id: &str) -> AppResult<Vec<String>> {
        let member = member.trim().to_lowercase();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Wall lock failed".to_string())?;
        if !data.kits.iter().any(|kit| kit.id == kit_id) {
            return Err(no_such_kit());
        }
        let mut held: Vec<String> = match data.installed.get(&member) {
            Some(ids) => ids.clone(),
            None => data.kits.iter().map(|kit| kit.id.clone()).collect(),
        };
        held.retain(|id| id != kit_id);
        data.installed.insert(member, held.clone());
        self.save(&data)?;
        Ok(held)
    }
}

/// A build recipe (KIT-WALL.md §4.4): the kit entry's own
/// words, minus the parts the tool stamps (tier, tier words,
/// source, published_at), plus where the source stands and
/// which of it the fingerprint covers.
#[derive(Clone, Debug, Deserialize)]
pub struct KitRecipe {
    pub id: String,
    pub name: String,
    pub one_word: String,
    pub sigil: String,
    pub version: String,
    pub maker: String,
    pub open: bool,
    pub price: String,
    pub binding: KitBinding,
    pub label: KitLabel,
    pub source_path: String,
    pub source_include: Vec<String>,
    #[serde(default)]
    pub manifest_path: Option<String>,
}

/// The fingerprint of a kit's source: sha256 over the sorted
/// (relpath, size, sha256(content)) lines of every file under
/// the included subpaths. A symlink that escapes the source
/// root is refused; a file over the cap is skipped with a
/// printed note.
pub fn fingerprint_source(
    source_root: &Path,
    includes: &[String],
) -> AppResult<(String, Vec<String>)> {
    let root = source_root
        .canonicalize()
        .map_err(|error| format!("Could not read {}: {error}", source_root.display()))?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for include in includes {
        let path = root.join(include);
        if !path.exists() {
            return Err(format!(
                "The recipe names a source path that does not stand: {include}."
            ));
        }
        collect_files(&root, &path, &mut files)?;
    }
    files.sort();
    files.dedup();
    let mut hasher = Sha256::new();
    for (relative, path) in &files {
        let metadata = std::fs::metadata(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        if metadata.len() > FINGERPRINT_FILE_CAP {
            notes.push(format!(
                "Skipping {relative}: larger than 16 MiB, not source."
            ));
            continue;
        }
        let bytes = crate::state_seal::read(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let line = format!("{relative}\n{}\n{}\n", bytes.len(), sha256_hex(&bytes));
        hasher.update(line.as_bytes());
    }
    Ok((sha256_hex(&hasher.finalize()), notes))
}

fn collect_files(root: &Path, path: &Path, out: &mut Vec<(String, PathBuf)>) -> AppResult<()> {
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if !canonical.starts_with(root) {
        return Err(format!(
            "A source path steps outside the source root: {}.",
            path.display()
        ));
    }
    let metadata = std::fs::metadata(&canonical)
        .map_err(|error| format!("Could not read {}: {error}", canonical.display()))?;
    if metadata.is_dir() {
        let entries = std::fs::read_dir(&canonical)
            .map_err(|error| format!("Could not read {}: {error}", canonical.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("Could not read {}: {error}", canonical.display()))?;
            collect_files(root, &entry.path(), out)?;
        }
        Ok(())
    } else {
        let relative = canonical
            .strip_prefix(root)
            .map_err(|_| "A source path steps outside the source root.".to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        out.push((relative, canonical));
        Ok(())
    }
}

/// `forge publish <recipe-dir>`: read the recipe, validate the
/// LABEL, check it against the manifest when the recipe names
/// one, fingerprint the source, stamp the tier, and stand the
/// kit on the Wall of the store given. Nothing is written on
/// any refusal. Answers the one plain line the tool prints.
pub fn publish_recipe(store: &WallStore, recipe_dir: &Path, now: u64) -> AppResult<String> {
    let recipe_path = recipe_dir.join("kit.json");
    let text = crate::state_seal::read_to_string(&recipe_path)
        .map_err(|error| format!("Could not read {}: {error}", recipe_path.display()))?;
    let recipe: KitRecipe = serde_json::from_str(&text).map_err(|error| {
        format!(
            "The recipe at {} does not parse: {error}",
            recipe_path.display()
        )
    })?;
    let source_root = PathBuf::from(&recipe.source_path);
    if !source_root.is_dir() {
        return Err(format!(
            "The recipe's source_path does not stand: {}.",
            recipe.source_path
        ));
    }
    if let Some(manifest_path) = &recipe.manifest_path {
        let manifest = crate::state_seal::read_to_string(manifest_path)
            .map_err(|error| format!("Could not read the manifest at {manifest_path}: {error}"))?;
        check_manifest(&recipe.label, &manifest)?;
    }
    let (fingerprint, notes) = fingerprint_source(&source_root, &recipe.source_include)?;
    for note in &notes {
        eprintln!("{note}");
    }
    let recipe_repo_head = Command::new("git")
        .arg("-C")
        .arg(recipe_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|head| head.trim().to_string())
        .filter(|head| !head.is_empty());
    let entry = KitEntry {
        id: recipe.id.clone(),
        name: recipe.name,
        one_word: recipe.one_word,
        sigil: recipe.sigil,
        version: recipe.version.clone(),
        maker: recipe.maker,
        tier: TIER.to_string(),
        tier_words: TIER_WORDS.to_string(),
        open: recipe.open,
        price: recipe.price,
        binding: recipe.binding,
        label: recipe.label,
        source: KitSource {
            recipe_repo_head,
            fingerprint: fingerprint.clone(),
        },
        published_at: now,
    };
    let published = store.publish(entry, now)?;
    let short: String = fingerprint.chars().take(12).collect();
    Ok(format!(
        "Published {} version {} to the Wall. Fingerprint {short}.",
        published.id, published.version
    ))
}

/// The Wall as `forge list` reads it: one line per standing
/// kit, or the empty sentence.
pub fn list_lines(store: &WallStore) -> AppResult<Vec<String>> {
    let kits = store.kits()?;
    if kits.is_empty() {
        return Ok(vec!["The Wall is empty.".to_string()]);
    }
    Ok(kits
        .iter()
        .map(|kit| {
            format!(
                "{} version {} (published at {})",
                kit.id, kit.version, kit.published_at
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    fn kit(id: &str, version: &str) -> KitEntry {
        KitEntry {
            id: id.to_string(),
            name: format!("THE {}", id.to_uppercase()),
            one_word: id.to_uppercase(),
            sigil: "➤".to_string(),
            version: version.to_string(),
            maker: "knight".to_string(),
            tier: TIER.to_string(),
            tier_words: TIER_WORDS.to_string(),
            open: true,
            price: "Free".to_string(),
            binding: KitBinding {
                kind: "space".to_string(),
                space: Some(28),
            },
            label: KitLabel {
                does: vec!["It does one plain thing.".to_string()],
                permissions: vec![KitPermission {
                    name: "Where you are".to_string(),
                    purpose: "To show the map around you.".to_string(),
                    android: Some("android.permission.ACCESS_FINE_LOCATION".to_string()),
                }],
                talks: "Your node only.".to_string(),
                keeps: "It keeps nothing of yours.".to_string(),
                updates: "New versions are new drops.".to_string(),
                uninstall: "Taking it off takes its room only.".to_string(),
            },
            source: KitSource {
                recipe_repo_head: None,
                fingerprint: empty_hash(),
            },
            published_at: 0,
        }
    }

    fn store() -> (tempfile::TempDir, WallStore) {
        let dir = tempdir().expect("tempdir");
        let store = WallStore::load_from_path(dir.path().join("wall.json")).expect("wall store");
        (dir, store)
    }

    #[test]
    fn a_permission_with_no_purpose_is_refused() {
        let (_dir, store) = store();
        let mut entry = kit("road", "1");
        entry.label.permissions[0].purpose = "  ".to_string();
        let error = store.publish(entry, 100).expect_err("must refuse");
        assert!(error.contains("has no purpose"), "{error}");
        assert!(store.kits().expect("kits").is_empty());
        assert_eq!(store.index_hash().expect("hash"), empty_hash());
    }

    #[test]
    fn a_manifest_missing_permission_is_refused() {
        let mut label = kit("road", "1").label;
        let manifest =
            "<manifest><uses-permission android:name=\"android.permission.INTERNET\"/></manifest>";
        let error = check_manifest(&label, manifest).expect_err("must refuse");
        assert_eq!(
            error,
            "The LABEL names a permission the app does not hold: android.permission.ACCESS_FINE_LOCATION."
        );
        // And the same LABEL passes against a manifest that holds it.
        label.permissions[0].android = Some("android.permission.INTERNET".to_string());
        check_manifest(&label, manifest).expect("held permission passes");
    }

    #[test]
    fn two_publishes_chain_their_hashes() {
        let (_dir, store) = store();
        let first = store.publish(kit("road", "1"), 100).expect("publish");
        let second = store.publish(kit("kart", "1"), 200).expect("publish");
        let log = store.publish_log().expect("log");
        assert_eq!(log.len(), 2);
        // The first line chains from the empty hash.
        let canonical_first = serde_json::to_string(&first).expect("canonical");
        let mut hasher = Sha256::new();
        hasher.update(empty_hash().as_bytes());
        hasher.update(canonical_first.as_bytes());
        assert_eq!(log[0].entry_hash, sha256_hex(&hasher.finalize()));
        // The second line chains from the first.
        let canonical_second = serde_json::to_string(&second).expect("canonical");
        let mut hasher = Sha256::new();
        hasher.update(log[0].entry_hash.as_bytes());
        hasher.update(canonical_second.as_bytes());
        assert_eq!(log[1].entry_hash, sha256_hex(&hasher.finalize()));
        assert_eq!(store.index_hash().expect("index"), log[1].entry_hash);
    }

    #[test]
    fn replacing_a_kit_keeps_every_publish_in_the_log() {
        let (_dir, store) = store();
        store.publish(kit("road", "1"), 100).expect("publish");
        store.publish(kit("road", "2"), 200).expect("republish");
        let kits = store.kits().expect("kits");
        assert_eq!(kits.len(), 1);
        assert_eq!(kits[0].version, "2");
        let log = store.publish_log().expect("log");
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].version, "1");
        assert_eq!(log[1].version, "2");
    }

    #[test]
    fn installed_defaults_to_everything_and_moves_idempotently() {
        let (_dir, store) = store();
        store.publish(kit("road", "1"), 100).expect("publish");
        store.publish(kit("kart", "1"), 100).expect("publish");
        // No record: the member holds the whole shelf.
        assert_eq!(
            store.installed_for("dame").expect("installed"),
            vec!["road".to_string(), "kart".to_string()]
        );
        // Remove one, twice: the second removal changes nothing.
        let held = store.remove("dame", "road").expect("remove");
        assert_eq!(held, vec!["kart".to_string()]);
        let held = store.remove("dame", "road").expect("remove again");
        assert_eq!(held, vec!["kart".to_string()]);
        // A kit published later does not sneak back into a
        // recorded set.
        store.publish(kit("sentry", "1"), 100).expect("publish");
        assert_eq!(
            store.installed_for("dame").expect("installed"),
            vec!["kart".to_string()]
        );
        // Install it, twice: idempotent, and order is take order.
        let held = store.install("dame", "sentry").expect("install");
        assert_eq!(held, vec!["kart".to_string(), "sentry".to_string()]);
        let held = store.install("dame", "sentry").expect("install again");
        assert_eq!(held, vec!["kart".to_string(), "sentry".to_string()]);
        // Another member still holds everything.
        assert_eq!(store.installed_for("knight").expect("installed").len(), 3);
        // Unknown kits refuse in the one sentence, both ways.
        assert_eq!(
            store.install("dame", "nope").expect_err("refuse"),
            no_such_kit()
        );
        assert_eq!(
            store.remove("dame", "nope").expect_err("refuse"),
            no_such_kit()
        );
    }

    #[test]
    fn the_road_answer_strips_the_android_words() {
        let entry = kit("road", "1");
        let shown = kit_json(&entry);
        assert_eq!(shown["label"]["permissions"][0]["name"], "Where you are");
        assert_eq!(
            shown["label"]["permissions"][0]["for"],
            "To show the map around you."
        );
        assert!(shown["label"]["permissions"][0].get("android").is_none());
        assert_eq!(shown["tier"], "developer-signed");
        assert_eq!(shown["binding"]["space"], 28);
    }

    #[test]
    fn a_fixture_recipe_publishes_and_a_lying_one_writes_nothing() {
        let dir = tempdir().expect("tempdir");
        let source = dir.path().join("src-tree");
        std::fs::create_dir_all(source.join("app")).expect("source dirs");
        std::fs::write(source.join("app/main.txt"), "the source").expect("source file");
        let manifest = dir.path().join("AndroidManifest.xml");
        std::fs::write(
            &manifest,
            "<manifest><uses-permission android:name=\"android.permission.INTERNET\"/></manifest>",
        )
        .expect("manifest");
        let recipe_dir = dir.path().join("recipe");
        std::fs::create_dir_all(&recipe_dir).expect("recipe dir");
        let recipe = json!({
            "id": "fixture",
            "name": "THE FIXTURE",
            "one_word": "FIXTURE",
            "sigil": "✦",
            "version": "1",
            "maker": "knight",
            "open": true,
            "price": "Free",
            "binding": { "kind": "channels-door" },
            "label": {
                "does": ["A fixture kit, for the proof."],
                "permissions": [{
                    "name": "The internet",
                    "for": "To fetch the fixture.",
                    "android": "android.permission.INTERNET"
                }],
                "talks": "Your node only.",
                "keeps": "It keeps nothing of yours.",
                "updates": "New versions are new drops.",
                "uninstall": "Taking it off takes its room only."
            },
            "source_path": source.to_string_lossy(),
            "source_include": ["app"],
            "manifest_path": manifest.to_string_lossy(),
        });
        std::fs::write(
            recipe_dir.join("kit.json"),
            serde_json::to_string_pretty(&recipe).expect("recipe json"),
        )
        .expect("write recipe");
        let (_store_dir, store) = store();
        let line = publish_recipe(&store, &recipe_dir, 300).expect("publish");
        assert!(line.starts_with("Published fixture version 1 to the Wall. Fingerprint "));
        let kits = store.kits().expect("kits");
        assert_eq!(kits.len(), 1);
        assert_eq!(kits[0].source.fingerprint.len(), 64);
        assert_eq!(kits[0].tier, "developer-signed");

        // The same recipe claiming a permission the manifest
        // does not hold is refused, and the Wall does not move.
        let mut lying = recipe.clone();
        lying["label"]["permissions"][0]["android"] = json!("android.permission.CAMERA");
        std::fs::write(
            recipe_dir.join("kit.json"),
            serde_json::to_string_pretty(&lying).expect("recipe json"),
        )
        .expect("write lying recipe");
        let error = publish_recipe(&store, &recipe_dir, 400).expect_err("must refuse");
        assert_eq!(
            error,
            "The LABEL names a permission the app does not hold: android.permission.CAMERA."
        );
        assert_eq!(store.kits().expect("kits").len(), 1);
        assert_eq!(store.publish_log().expect("log").len(), 1);
    }
}
