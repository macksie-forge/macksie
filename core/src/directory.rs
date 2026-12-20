//! The Commons Business Directory (BUSINESS-DIRECTORY.md): every
//! business in the world the house's packs hold, hung on the
//! Commons place tree, each with a page rendered from dataset
//! facts and a thread that materializes on its first comment.
//!
//! THE PACK: region packs of Overture Maps Places records ride
//! the nav shelf beside the World Pack — one gzipped JSON-Lines
//! file per region (`biz-*.mbk-biz.gz`), line 1 a header (format,
//! pack version, region, Overture release, ingest date, the
//! attribution block, exact counts), then one line per business
//! with compact keys (see BUSINESS-DIRECTORY.md §3.3). A business
//! id is ours and stable across upstream churn —
//! `biz:<CC>:<ADMIN1>:<seq>`, colon-segmented and slash-free like
//! a place id — and each record carries its current GERS id and
//! its source keys. A record the upstream forgot stands as a
//! retired stub (`{"i": <id>, "r": true}`) so its thread never
//! dangles. Each record is anchored to the GeoNames place it
//! belongs to, with the method and distance stored on the record
//! and the display honest about it: "in {place}" for a name
//! match, "near {place}" for the nearest place, "listed under
//! {place}" for an admin anchor.
//!
//! THE INDEX: [`BusinessIndex`] loads every pack in the
//! configured directory at bind, mirroring the World Pack's
//! two-pass build — records first, then the indexes: by business
//! id, by anchor place (each record indexed under EVERY ancestor
//! of its anchor place too, so a place's subtree reading is a
//! direct lookup, never a walk), and a normalized-name search
//! index. Loading never fails the bind: the caller turns any
//! error into "not shelved" and the roads answer one plain
//! sentence.
//!
//! THE STORE: the community layer only — which Plaza topic
//! carries each business's thread, and the moderation bridge
//! that gives each comment its namespaced numeric id (see
//! [`DIRECTORY_ID_BASE`]). Dataset facts are never in the store
//! and never edited by members; a member's correction stands as
//! a labelled comment, proposed, never silent (§7). The store
//! is `directory.json` in the state dir (0600, tmp+rename — the
//! Teddy pattern), every field serde-defaulted, saved on every
//! mutation.
//!
//! A LISTING IS NOT A MEMBERSHIP: a business has no account, no
//! powers, and no way to pay for placement, ever. Commenting is
//! the seed-board rule — any member may comment on any business
//! (NOT the place board's belonging gate); the decision stands
//! here so it is a decision, not an inheritance. Family accounts
//! are refused on every directory road, reads included — the
//! Benevolence form — because the family version has no Commons
//! public life (KIDS-MODE); the refusal stands at the roads and
//! again in the store's speaking entry points.

use crate::accounts::AccountsStore;
use crate::error::AppResult;
use crate::paths::{state_dir, write_private_file_atomic};
use crate::places::{WorldTree, normalize_place_name};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const DIRECTORY_FILE: &str = "directory.json";

/// The one plain sentence the directory roads answer when this
/// house holds no business packs: the directory is not shelved
/// here yet, and nothing else in the house is affected.
pub const NOT_SHELVED: &str =
    "The business directory is not shelved on this house yet. The businesses are not here to walk.";

/// The one plain sentence a family account is answered with on
/// every directory road (see the module note): the family
/// version has no Commons public life at all.
pub const FAMILY_WORDS: &str =
    "A family member's words stay inside the family. The family version has no business directory.";

/// The offset every directory comment's numeric id stands at in
/// the Table's keyspace (BUSINESS-DIRECTORY.md §5). Talk message
/// ids are small sequential numbers; a directory comment's id is
/// `DIRECTORY_ID_BASE + comment_no`, disjoint from Talk's range
/// by construction, forever — so the Ten Marks, the collapse
/// arithmetic, case dedupe, and panel draws work on directory
/// comments unchanged, and the Table's own marks view skips this
/// range (the comments render on the directory's own surface).
pub const DIRECTORY_ID_BASE: u64 = 1 << 62;

/// The Table-keyspace id of one directory comment.
pub fn namespaced_id(comment_no: u64) -> u64 {
    DIRECTORY_ID_BASE + comment_no
}

/// The plain words a retired listing's page speaks: the thread
/// beneath stands intact; only the dataset fact has gone.
pub const RETIRED_WORDS: &str = "This listing has closed or moved in the directory's sources.";

/// One plain sentence saying what the directory is, spoken on
/// the coverage road.
pub const ABOUT_WORDS: &str = "The business directory: businesses from the Overture Maps places dataset, hung on the Commons place tree. Every business has a page of plain facts; a page costs nothing until a member speaks, and the first comment opens its thread.";

// ----------------------------------------------------------------
// The pack record
// ----------------------------------------------------------------

/// One source of one business record, with the licence that
/// source's data rides under (BUSINESS-DIRECTORY.md §1: the
/// licence is per-source, carried on the record).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SourceRef {
    #[serde(default)]
    pub dataset: String,
    /// The source's own record id — NULL on the pack's
    /// `Overture` source entry as shipped (it names no record
    /// of its own), so this field carries no presence
    /// assumption anywhere.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub license: String,
}

/// One business, as the pack speaks of it and the page renders
/// it. A retired stub carries only its id and `retired: true` —
/// the dataset fact is gone; the thread is not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusinessRecord {
    pub id: String,
    pub gers: String,
    pub name: String,
    pub basic_category: String,
    pub taxonomy: String,
    pub address_freeform: String,
    pub address_locality: String,
    pub address_region: String,
    pub address_postcode: String,
    pub address_country: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub phones: Vec<String>,
    pub websites: Vec<String>,
    pub brand: String,
    pub sources: Vec<SourceRef>,
    pub confidence: Option<f64>,
    pub operating_status: String,
    /// The place this business hangs on, and how it got there:
    /// the method word the pipeline recorded (`name_match`,
    /// `nearest`, or `admin`) and the distance in metres for a
    /// nearest anchor.
    pub anchor_place: String,
    pub anchor_method: String,
    pub anchor_distance: Option<f64>,
    /// The gazetteer place the anchor was found at, when the
    /// pipeline walked it up to a tree ancestor (the pack's
    /// `anchor.g`): the below-floor place's own name, carried
    /// so the page can be honest about where the business
    /// actually sits. Empty when the anchor stands as found.
    pub anchor_gazetteer: String,
    pub retired: bool,
    /// The pack this record rode in on, by its place in the
    /// index's pack list: its version, region, Overture
    /// release, and ingest date stand once on the `PackInfo`,
    /// not cloned into every record — the record's refresh
    /// rides the pack, not the line (§3.3), and at 1.45M
    /// records the difference is the load's whole memory of
    /// repeated words.
    pub pack: usize,
}

impl BusinessRecord {
    /// The anchor's display words (§3.4): "in {place}" for a
    /// name match, "near {place}" for the nearest place,
    /// "listed under {place}" for an admin anchor — never a
    /// forced wrong town.
    pub fn anchor_words(&self, place_name: &str) -> String {
        if self.anchor_method == "nearest" {
            format!("near {place_name}")
        } else if self.anchor_method == "admin" {
            format!("listed under {place_name}")
        } else {
            format!("in {place_name}")
        }
    }
}

/// One pack's header facts, as the coverage road speaks them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackInfo {
    pub region: String,
    pub file: String,
    pub pack_version: String,
    pub overture_release: String,
    pub ingested_at: String,
    pub count: usize,
    pub attribution: String,
}

/// One business line of the pack stream (compact keys per
/// BUSINESS-DIRECTORY.md §3.3).
#[derive(Deserialize)]
struct PackBizLine {
    i: String,
    #[serde(default)]
    g: Option<String>,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    bc: Option<String>,
    #[serde(default)]
    tx: Option<String>,
    #[serde(default)]
    addr: Option<PackAddr>,
    #[serde(default)]
    la: Option<f64>,
    #[serde(default)]
    lo: Option<f64>,
    #[serde(default)]
    ph: Vec<String>,
    #[serde(default)]
    web: Vec<String>,
    #[serde(default)]
    br: Option<String>,
    #[serde(default)]
    src: Vec<SourceRef>,
    #[serde(default)]
    conf: Option<f64>,
    #[serde(default)]
    os: Option<String>,
    #[serde(default)]
    anchor: Option<PackAnchor>,
    #[serde(default)]
    r: Option<bool>,
}

#[derive(Deserialize)]
struct PackAddr {
    #[serde(default)]
    freeform: Option<String>,
    #[serde(default)]
    locality: Option<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    postcode: Option<String>,
    #[serde(default)]
    country: Option<String>,
}

#[derive(Deserialize)]
struct PackAnchor {
    #[serde(default)]
    p: Option<String>,
    #[serde(default)]
    m: Option<String>,
    #[serde(default)]
    d: Option<f64>,
    /// The gazetteer place name a walked-up anchor was found
    /// at (see `BusinessRecord::anchor_gazetteer`). Any other
    /// key the pipeline adds is ignored, never rejected.
    #[serde(default)]
    g: Option<String>,
}

// ----------------------------------------------------------------
// The index (packs, read-only)
// ----------------------------------------------------------------

/// Every business pack on the shelf, held in memory: the
/// records, an id map, the anchor index (each record under its
/// anchor place AND every ancestor of it, so subtree reads are
/// direct), and the normalized-name search index.
pub struct BusinessIndex {
    records: Vec<BusinessRecord>,
    by_id: HashMap<String, usize>,
    by_place: HashMap<String, Vec<usize>>,
    name_index: HashMap<String, Vec<usize>>,
    packs: Vec<PackInfo>,
}

impl BusinessIndex {
    /// Load every `biz-*.mbk-biz.gz` pack in `dir`, in file-name
    /// order. `tree` is the World Pack skeleton the records hang
    /// on: with it, each record is indexed under every ancestor
    /// of its anchor place; without it, under its anchor alone.
    /// Any failure is an error the CALLER turns into "not
    /// shelved"; loading the directory is never a boot failure.
    pub fn load_dir(dir: &Path, tree: Option<&WorldTree>) -> AppResult<Self> {
        let mut files: Vec<PathBuf> = Vec::new();
        let entries = std::fs::read_dir(dir)
            .map_err(|error| format!("Could not read {}: {error}", dir.display()))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("Could not read the packs shelf: {error}"))?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("biz-") && name.ends_with(".mbk-biz.gz") {
                files.push(entry.path());
            }
        }
        files.sort();
        if files.is_empty() {
            return Err(format!("No business packs stand in {}", dir.display()));
        }
        let mut index = Self {
            records: Vec::new(),
            by_id: HashMap::new(),
            by_place: HashMap::new(),
            name_index: HashMap::new(),
            packs: Vec::new(),
        };
        for path in &files {
            let bytes = crate::state_seal::read(path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            index.merge_gz_bytes(&bytes, &file_name)?;
        }
        index.build_indexes(tree);
        Ok(index)
    }

    /// Build an index from one pack's gzipped bytes (the unit
    /// tests fabricate small packs in exactly this format).
    pub fn from_gz_bytes(bytes: &[u8], tree: Option<&WorldTree>) -> AppResult<Self> {
        let mut index = Self {
            records: Vec::new(),
            by_id: HashMap::new(),
            by_place: HashMap::new(),
            name_index: HashMap::new(),
            packs: Vec::new(),
        };
        index.merge_gz_bytes(bytes, "fixture")?;
        index.build_indexes(tree);
        Ok(index)
    }

    fn merge_gz_bytes(&mut self, bytes: &[u8], file_name: &str) -> AppResult<()> {
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut text = String::new();
        decoder
            .read_to_string(&mut text)
            .map_err(|error| format!("Could not unpack a business pack: {error}"))?;
        self.merge_jsonl(&text, file_name)
    }

    fn merge_jsonl(&mut self, text: &str, file_name: &str) -> AppResult<()> {
        let mut header = serde_json::Value::Null;
        let mut raw: Vec<PackBizLine> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            // One pass per line (the shelf's real pack holds
            // 1.45M of them): a business line parses straight
            // into its compact struct; only a line that is not
            // one — the header — is read as a value, for its
            // `format` key.
            match serde_json::from_str::<PackBizLine>(line) {
                Ok(record) => raw.push(record),
                Err(error) => {
                    let value: serde_json::Value = serde_json::from_str(line).map_err(|_| {
                        format!("Could not parse business pack line {}: {error}", index + 1)
                    })?;
                    if value.get("format").is_some() {
                        header = value;
                        continue;
                    }
                    return Err(format!(
                        "Could not parse business pack line {}: {error}",
                        index + 1
                    ));
                }
            }
        }
        let pack_index = self.packs.len();
        let header_str = |key: &str| {
            header
                .get(key)
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string()
        };
        let pack_version = header_str("pack_version");
        let region = header_str("region");
        let overture_release = header_str("overture_release");
        let ingested_at = header_str("ingested_at");
        let attribution = header_str("attribution");
        let count = raw.len();
        for line in raw {
            let addr = line.addr;
            let anchor = line.anchor;
            let record = BusinessRecord {
                id: line.i,
                gers: line.g.unwrap_or_default(),
                name: line.n.unwrap_or_default(),
                basic_category: line.bc.unwrap_or_default(),
                taxonomy: line.tx.unwrap_or_default(),
                address_freeform: addr
                    .as_ref()
                    .and_then(|addr| addr.freeform.clone())
                    .unwrap_or_default(),
                address_locality: addr
                    .as_ref()
                    .and_then(|addr| addr.locality.clone())
                    .unwrap_or_default(),
                address_region: addr
                    .as_ref()
                    .and_then(|addr| addr.region.clone())
                    .unwrap_or_default(),
                address_postcode: addr
                    .as_ref()
                    .and_then(|addr| addr.postcode.clone())
                    .unwrap_or_default(),
                address_country: addr
                    .as_ref()
                    .and_then(|addr| addr.country.clone())
                    .unwrap_or_default(),
                lat: line.la,
                lon: line.lo,
                phones: line.ph,
                websites: line.web,
                brand: line.br.unwrap_or_default(),
                sources: line.src,
                confidence: line.conf,
                operating_status: line.os.unwrap_or_default(),
                anchor_place: anchor
                    .as_ref()
                    .and_then(|anchor| anchor.p.clone())
                    .unwrap_or_default(),
                anchor_method: anchor
                    .as_ref()
                    .and_then(|anchor| anchor.m.clone())
                    .unwrap_or_default(),
                anchor_distance: anchor.as_ref().and_then(|anchor| anchor.d),
                anchor_gazetteer: anchor.and_then(|anchor| anchor.g).unwrap_or_default(),
                retired: line.r.unwrap_or(false),
                pack: pack_index,
            };
            // A refreshed pack may re-speak a record: the later
            // file's line stands (its facts are the fresher).
            if let Some(&existing) = self.by_id.get(&record.id) {
                self.records[existing] = record;
            } else {
                self.by_id.insert(record.id.clone(), self.records.len());
                self.records.push(record);
            }
        }
        self.packs.push(PackInfo {
            region,
            file: file_name.to_string(),
            pack_version,
            overture_release,
            ingested_at,
            count,
            attribution,
        });
        Ok(())
    }

    /// The second pass (the WorldTree pattern): the anchor
    /// index and the name index are built once, whole, after
    /// every pack has merged.
    fn build_indexes(&mut self, tree: Option<&WorldTree>) {
        self.by_place.clear();
        self.name_index.clear();
        for (position, record) in self.records.iter().enumerate() {
            if record.retired {
                continue;
            }
            let mut places: Vec<String> = vec![record.anchor_place.clone()];
            if let Some(tree) = tree {
                for ancestor in tree.ancestors_of(&record.anchor_place) {
                    places.push(ancestor.id.clone());
                }
            }
            places.sort();
            places.dedup();
            for place in places {
                self.by_place.entry(place).or_default().push(position);
            }
            let mut tokens: Vec<String> = name_tokens(&record.name);
            tokens.extend(name_tokens(&record.brand));
            tokens.sort();
            tokens.dedup();
            for token in tokens {
                self.name_index.entry(token).or_default().push(position);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.records.iter().filter(|record| !record.retired).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every record the packs hold, retired stubs included.
    pub fn total_records(&self) -> usize {
        self.records.len()
    }

    pub fn packs(&self) -> &[PackInfo] {
        &self.packs
    }

    /// The attribution block the packs carry (the first pack's
    /// header speaks for the shelf; every pack carries its own
    /// release's truth).
    pub fn attribution(&self) -> &str {
        self.packs
            .first()
            .map(|pack| pack.attribution.as_str())
            .unwrap_or("")
    }

    /// One business by its id — retired stubs included, so a
    /// vanished listing's page and thread never dangle.
    pub fn get(&self, biz_id: &str) -> Option<&BusinessRecord> {
        self.by_id.get(biz_id).map(|&index| &self.records[index])
    }

    /// The standing (not retired) businesses indexed under a
    /// place — its whole subtree, by the ancestor indexing.
    pub fn businesses_under(&self, place_id: &str) -> Vec<&BusinessRecord> {
        match self.by_place.get(place_id) {
            Some(positions) => positions
                .iter()
                .map(|&position| &self.records[position])
                .collect(),
            None => Vec::new(),
        }
    }

    /// The true pack count of businesses standing under a place.
    pub fn count_under(&self, place_id: &str) -> usize {
        self.by_place
            .get(place_id)
            .map(|list| list.len())
            .unwrap_or(0)
    }

    /// Name search over the normalized-name index: every query
    /// token must be a prefix of one of the business's name (or
    /// brand) tokens. An optional place filter keeps only
    /// businesses indexed under that place's subtree.
    pub fn search(&self, query: &str, place: Option<&str>) -> Vec<&BusinessRecord> {
        let query_tokens = name_tokens(query);
        if query_tokens.is_empty() {
            return Vec::new();
        }
        let mut matched: Option<Vec<usize>> = None;
        for token in &query_tokens {
            let mut hits: Vec<usize> = Vec::new();
            for (name_token, positions) in &self.name_index {
                if name_token.starts_with(token.as_str()) {
                    hits.extend(positions.iter().copied());
                }
            }
            hits.sort_unstable();
            hits.dedup();
            matched = Some(match matched {
                None => hits,
                Some(previous) => {
                    let hit_set: std::collections::HashSet<usize> = hits.iter().copied().collect();
                    previous
                        .into_iter()
                        .filter(|position| hit_set.contains(position))
                        .collect()
                }
            });
        }
        let mut results: Vec<&BusinessRecord> = matched
            .unwrap_or_default()
            .iter()
            .map(|&position| &self.records[position])
            .collect();
        if let Some(place_id) = place {
            let under: Vec<usize> = self.by_place.get(place_id).cloned().unwrap_or_default();
            results.retain(|record| {
                self.by_id
                    .get(&record.id)
                    .map(|position| under.contains(position))
                    .unwrap_or(false)
            });
        }
        results
    }
}

/// The tokens a name is searched by: the normalized name split
/// on anything that is not a letter or a number.
fn name_tokens(name: &str) -> Vec<String> {
    normalize_place_name(name)
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

// ----------------------------------------------------------------
// The store (the community layer)
// ----------------------------------------------------------------

/// One business's thread, as the directory founded it: the
/// Plaza topic that carries it, who founded it and when, and
/// the name/GERS snapshots from founding day (the listing may
/// churn upstream; the thread's birth record does not).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ThreadRecord {
    #[serde(default)]
    pub topic_id: String,
    #[serde(default)]
    pub founded_by: String,
    #[serde(default)]
    pub founded_at_unix: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub gers: String,
    #[serde(default)]
    pub last_comment_at_unix: u64,
}

/// One comment's bridge record: which business it stands on and
/// which Plaza post carries its words, plus its hold state —
/// the directory's half of a Hunt quarantine and of a Table
/// verdict (the words themselves live in the Plaza, always).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CommentRecord {
    #[serde(default)]
    pub biz_id: String,
    #[serde(default)]
    pub post_id: String,
    /// Held under the Hunt: the body leaves every read at once.
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub quarantined: bool,
    /// Removed by a Table verdict: preserved here, gone from
    /// every read.
    #[serde(default)]
    pub removed: bool,
}

#[derive(Default, Deserialize, Serialize)]
struct DirectoryData {
    #[serde(default)]
    threads: std::collections::BTreeMap<String, ThreadRecord>,
    #[serde(default)]
    comments: std::collections::BTreeMap<u64, CommentRecord>,
    /// Post ids that stand as proposed corrections (§7).
    #[serde(default)]
    corrections: Vec<String>,
    /// The comment sequence: the next number to hand out,
    /// never reused. Comment numbers key the Table bridge at
    /// [`DIRECTORY_ID_BASE`] + number.
    #[serde(default)]
    next_comment: u64,
}

pub struct DirectoryStore {
    path: PathBuf,
    inner: Mutex<DirectoryData>,
}

pub fn load_directory_store(base_dir: Option<&Path>) -> AppResult<DirectoryStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    DirectoryStore::load_from_path(dir.join(DIRECTORY_FILE))
}

impl DirectoryStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data = match crate::state_seal::read(&path) {
            Ok(bytes) if !bytes.is_empty() => serde_json::from_slice::<DirectoryData>(&bytes)
                .map_err(|error| format!("Could not parse the directory store: {error}"))?,
            _ => DirectoryData::default(),
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &DirectoryData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not write the directory store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, DirectoryData>> {
        self.inner
            .lock()
            .map_err(|_| "Directory lock failed".to_string())
    }

    /// The family gate inside the store's speaking entry
    /// points (defence in depth, the Benevolence pattern): a
    /// family account's words never enter the directory, even
    /// if a road forgot to ask.
    fn guard_speaker(accounts: &AccountsStore, member: &str) -> AppResult<()> {
        if accounts.is_family(member) {
            return Err(FAMILY_WORDS.to_string());
        }
        Ok(())
    }

    /// The thread standing on a business, if one has been
    /// founded — the page's thread summary reads this.
    pub fn thread(&self, biz_id: &str) -> AppResult<Option<ThreadRecord>> {
        Ok(self.lock()?.threads.get(biz_id).cloned())
    }

    /// Every founded thread (the discussed ordering reads the
    /// last-comment moments from these).
    pub fn threads(&self) -> AppResult<Vec<(String, ThreadRecord)>> {
        Ok(self
            .lock()?
            .threads
            .iter()
            .map(|(biz_id, thread)| (biz_id.clone(), thread.clone()))
            .collect())
    }

    /// Found a business's thread and record its first comment
    /// in ONE save: the mapping and the comment stand together
    /// or not at all, and a refused post (the roads validate
    /// before they call) founds nothing. Returns the comment's
    /// number — its Table key is [`namespaced_id`] of it.
    #[allow(clippy::too_many_arguments)]
    pub fn found_and_record(
        &self,
        accounts: &AccountsStore,
        biz_id: &str,
        topic_id: &str,
        founder: &str,
        name_snapshot: &str,
        gers_snapshot: &str,
        post_id: &str,
        correction: bool,
        now: u64,
    ) -> AppResult<u64> {
        Self::guard_speaker(accounts, founder)?;
        let mut data = self.lock()?;
        data.threads
            .entry(biz_id.to_string())
            .or_insert(ThreadRecord {
                topic_id: topic_id.to_string(),
                founded_by: founder.to_string(),
                founded_at_unix: now,
                name: name_snapshot.to_string(),
                gers: gers_snapshot.to_string(),
                last_comment_at_unix: now,
            });
        if let Some(thread) = data.threads.get_mut(biz_id) {
            thread.last_comment_at_unix = now;
        }
        let comment_no = Self::record_locked(&mut data, biz_id, post_id, correction);
        self.save(&data)?;
        Ok(comment_no)
    }

    /// Record a comment on a thread that already stands.
    /// Returns its comment number.
    pub fn record_comment(
        &self,
        accounts: &AccountsStore,
        biz_id: &str,
        author: &str,
        post_id: &str,
        correction: bool,
        now: u64,
    ) -> AppResult<u64> {
        Self::guard_speaker(accounts, author)?;
        let mut data = self.lock()?;
        if !data.threads.contains_key(biz_id) {
            return Err("That business has no thread standing.".to_string());
        }
        if let Some(thread) = data.threads.get_mut(biz_id) {
            thread.last_comment_at_unix = now;
        }
        let comment_no = Self::record_locked(&mut data, biz_id, post_id, correction);
        self.save(&data)?;
        Ok(comment_no)
    }

    fn record_locked(
        data: &mut DirectoryData,
        biz_id: &str,
        post_id: &str,
        correction: bool,
    ) -> u64 {
        let comment_no = if data.next_comment == 0 {
            1
        } else {
            data.next_comment
        };
        data.comments.insert(
            comment_no,
            CommentRecord {
                biz_id: biz_id.to_string(),
                post_id: post_id.to_string(),
                held: false,
                quarantined: false,
                removed: false,
            },
        );
        data.next_comment = comment_no + 1;
        if correction && !data.corrections.iter().any(|id| id == post_id) {
            data.corrections.push(post_id.to_string());
        }
        comment_no
    }

    /// One comment by its Plaza post id: its number and record.
    pub fn comment_by_post(&self, post_id: &str) -> AppResult<Option<(u64, CommentRecord)>> {
        let data = self.lock()?;
        Ok(data
            .comments
            .iter()
            .find(|(_, record)| record.post_id == post_id)
            .map(|(no, record)| (*no, record.clone())))
    }

    /// One comment by its number.
    pub fn comment_by_no(&self, comment_no: u64) -> AppResult<Option<CommentRecord>> {
        Ok(self.lock()?.comments.get(&comment_no).cloned())
    }

    /// Whether a post stands as a proposed correction.
    pub fn is_correction(&self, post_id: &str) -> AppResult<bool> {
        Ok(self.lock()?.corrections.iter().any(|id| id == post_id))
    }

    /// The standing comments on one business (removed comments
    /// are gone from the count, as they are from every read).
    pub fn comment_count(&self, biz_id: &str) -> AppResult<usize> {
        Ok(self
            .lock()?
            .comments
            .values()
            .filter(|record| record.biz_id == biz_id && !record.removed)
            .count())
    }

    /// The standing proposed corrections on one business.
    pub fn correction_count(&self, biz_id: &str) -> AppResult<usize> {
        let data = self.lock()?;
        Ok(data
            .corrections
            .iter()
            .filter(|post_id| {
                data.comments.values().any(|record| {
                    &record.post_id == *post_id && record.biz_id == biz_id && !record.removed
                })
            })
            .count())
    }

    /// The Hunt's hold (the directory half of a quarantine):
    /// the comment's body leaves every read at once, preserved
    /// here and in the Plaza until the Table speaks.
    pub fn hold_comment(&self, post_id: &str) -> AppResult<()> {
        let mut data = self.lock()?;
        let record = data
            .comments
            .values_mut()
            .find(|record| record.post_id == post_id)
            .ok_or_else(|| "No comment by that name.".to_string())?;
        record.held = true;
        record.quarantined = true;
        self.save(&data)
    }

    /// A Table verdict executes on a directory comment (the
    /// `cast_vote` branch for `CaseKind::BusinessComment`):
    /// Remove takes the comment out of every read, preserved in
    /// the record; Keep on a held comment lifts the hold.
    pub fn apply_verdict(&self, post_id: &str, keep: bool) -> AppResult<()> {
        let mut data = self.lock()?;
        let record = data
            .comments
            .values_mut()
            .find(|record| record.post_id == post_id)
            .ok_or_else(|| "No comment by that name.".to_string())?;
        if keep {
            record.held = false;
            record.quarantined = false;
        } else {
            record.removed = true;
        }
        self.save(&data)
    }

    /// An appeal's restore verdict on a directory comment: the
    /// words stand again, whole.
    pub fn restore_comment(&self, post_id: &str) -> AppResult<()> {
        let mut data = self.lock()?;
        let record = data
            .comments
            .values_mut()
            .find(|record| record.post_id == post_id)
            .ok_or_else(|| "No comment by that name.".to_string())?;
        record.removed = false;
        record.held = false;
        record.quarantined = false;
        self.save(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    const CRESTVIEW: &str = "pl:US:FL:Okaloosa:4152311";
    const OKALOOSA: &str = "pl:US:FL:Okaloosa";
    const FLORIDA: &str = "pl:US:FL";

    fn fixture_tree() -> WorldTree {
        let lines = [
            r#"{"format":"macksie-world-tree","format_version":1,"pack_version":"world-fixture"}"#,
            r#"{"i":"pl:EARTH","l":0,"n":"Earth"}"#,
            r#"{"i":"pl:CONT:NA","p":"pl:EARTH","l":1,"n":"North America"}"#,
            r#"{"i":"pl:US","p":"pl:CONT:NA","l":2,"n":"United States"}"#,
            r#"{"i":"pl:US:FL","p":"pl:US","l":3,"n":"Florida"}"#,
            r#"{"i":"pl:US:FL:Okaloosa","p":"pl:US:FL","l":4,"n":"Okaloosa County"}"#,
            r#"{"i":"pl:US:FL:Okaloosa:4152311","p":"pl:US:FL:Okaloosa","l":5,"n":"Crestview"}"#,
        ];
        let mut bytes: Vec<u8> = Vec::new();
        {
            let mut encoder =
                flate2::write::GzEncoder::new(&mut bytes, flate2::Compression::default());
            encoder
                .write_all(lines.join("\n").as_bytes())
                .expect("write fixture tree");
            encoder.finish().expect("finish fixture tree");
        }
        WorldTree::from_gz_bytes(&bytes).expect("fixture tree")
    }

    fn fixture_pack_bytes() -> Vec<u8> {
        let lines = [
            r#"{"format":"macksie-business-directory","format_version":1,"pack_version":"biz-fixture-1","region":"US-FL","overture_release":"2026-11-18.0","ingested_at":"2026-12-01","attribution":"© Overture Maps Foundation, places theme.","counts":{"total":4}}"#,
            r#"{"i":"biz:US:FL:1","g":"gers-1","n":"Sunrise Bakery","bc":"bakery","tx":"Bakery","addr":{"freeform":"123 Main St, Crestview, FL 32536","locality":"Crestview","region":"FL","postcode":"32536","country":"US"},"la":30.762,"lo":-86.571,"ph":["+1-850-555-0101"],"web":["https://sunrise.example"],"src":[{"dataset":"meta","id":"m-1","license":"CDLA-Permissive-2.0"},{"dataset":"Overture","id":null,"license":"CDLA-Permissive-2.0"}],"conf":0.9,"os":"operating","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"name_match","d":0}}"#,
            r#"{"i":"biz:US:FL:2","g":"gers-2","n":"Crestview Hardware","bc":"hardware_store","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"name_match","d":0}}"#,
            r#"{"i":"biz:US:FL:3","g":"gers-3","n":"Roadside Diner","bc":"restaurant","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"nearest","d":4200,"g":"Baker"}}"#,
            r#"{"i":"biz:US:FL:9","r":true}"#,
        ];
        let mut bytes: Vec<u8> = Vec::new();
        {
            let mut encoder =
                flate2::write::GzEncoder::new(&mut bytes, flate2::Compression::default());
            encoder
                .write_all(lines.join("\n").as_bytes())
                .expect("write fixture pack");
            encoder.finish().expect("finish fixture pack");
        }
        bytes
    }

    fn fixture_index() -> BusinessIndex {
        let tree = fixture_tree();
        BusinessIndex::from_gz_bytes(&fixture_pack_bytes(), Some(&tree)).expect("fixture index")
    }

    fn fixture_store() -> (tempfile::TempDir, DirectoryStore) {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = DirectoryStore::load_from_path(dir.path().join(DIRECTORY_FILE))
            .expect("directory store");
        (dir, store)
    }

    fn fixture_accounts() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        store.seed_account("ada", 100).expect("seed ada");
        store.seed_account("kiddo", 100).expect("seed kiddo");
        store.set_family("kiddo", true, 100).expect("mark family");
        (dir, store)
    }

    #[test]
    fn the_pack_loads_and_indexes_under_every_ancestor() {
        let index = fixture_index();
        assert_eq!(index.len(), 3);
        assert_eq!(index.total_records(), 4);
        assert_eq!(index.count_under(CRESTVIEW), 3);
        // The ancestor indexing: the county and the state hold
        // the same subtree count without any walk.
        assert_eq!(index.count_under(OKALOOSA), 3);
        assert_eq!(index.count_under(FLORIDA), 3);
        let bakery = index.get("biz:US:FL:1").expect("bakery");
        assert_eq!(bakery.name, "Sunrise Bakery");
        assert_eq!(bakery.anchor_words("Crestview"), "in Crestview");
        let diner = index.get("biz:US:FL:3").expect("diner");
        assert_eq!(diner.anchor_words("Crestview"), "near Crestview");
        assert_eq!(diner.anchor_distance, Some(4200.0));
        // The walked-up anchor carries its gazetteer name
        // (anchor.g), and the Overture source entry's null id
        // loads as no id — both as the real pack ships them.
        assert_eq!(diner.anchor_gazetteer, "Baker");
        let bakery = index.get("biz:US:FL:1").expect("bakery");
        assert_eq!(bakery.sources.len(), 2);
        assert_eq!(bakery.sources[0].id.as_deref(), Some("m-1"));
        assert_eq!(bakery.sources[1].dataset, "Overture");
        assert_eq!(bakery.sources[1].id, None);
        // The retired stub is held as a stub: its page never
        // dangles, and it stands in no list or count.
        let stub = index.get("biz:US:FL:9").expect("stub");
        assert!(stub.retired);
        assert!(index.businesses_under(CRESTVIEW).iter().all(|b| !b.retired));
        assert_eq!(index.packs()[0].overture_release, "2026-11-18.0");
        assert_eq!(
            index.attribution(),
            "© Overture Maps Foundation, places theme."
        );
    }

    #[test]
    fn search_finds_by_name_tokens_and_place() {
        let index = fixture_index();
        let hits = index.search("sunrise", None);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "biz:US:FL:1");
        // Prefix tokens match; a place filter keeps the subtree.
        assert_eq!(index.search("crest", None).len(), 1);
        assert_eq!(index.search("crest", Some(OKALOOSA)).len(), 1);
        assert_eq!(index.search("crest", Some("pl:US:PA")).len(), 0);
        assert!(index.search("", None).is_empty());
        assert!(index.search("nonexistent", None).is_empty());
    }

    #[test]
    fn the_store_founds_records_and_executes_verdicts() {
        let (_dir, store) = fixture_store();
        let (_adir, accounts) = fixture_accounts();
        let first = store
            .found_and_record(
                &accounts,
                "biz:US:FL:1",
                "topic-1",
                "ada",
                "Sunrise Bakery",
                "gers-1",
                "post-1",
                false,
                100,
            )
            .expect("found");
        assert_eq!(first, 1);
        assert_eq!(namespaced_id(first), DIRECTORY_ID_BASE + 1);
        let thread = store.thread("biz:US:FL:1").expect("read").expect("thread");
        assert_eq!(thread.topic_id, "topic-1");
        assert_eq!(thread.founded_by, "ada");
        assert_eq!(thread.founded_at_unix, 100);
        let second = store
            .record_comment(&accounts, "biz:US:FL:1", "ada", "post-2", true, 101)
            .expect("record");
        assert_eq!(second, 2);
        assert!(store.is_correction("post-2").expect("correction"));
        assert_eq!(store.comment_count("biz:US:FL:1").expect("count"), 2);
        assert_eq!(
            store.correction_count("biz:US:FL:1").expect("corrections"),
            1
        );
        // The Hunt's hold, then a Keep verdict lifts it.
        store.hold_comment("post-2").expect("hold");
        let (_, held) = store
            .comment_by_post("post-2")
            .expect("read")
            .expect("comment");
        assert!(held.held && held.quarantined);
        store.apply_verdict("post-2", true).expect("keep");
        let (_, kept) = store
            .comment_by_post("post-2")
            .expect("read")
            .expect("comment");
        assert!(!kept.held && !kept.quarantined && !kept.removed);
        // A Remove verdict takes the comment out of the count.
        store.apply_verdict("post-2", false).expect("remove");
        assert_eq!(store.comment_count("biz:US:FL:1").expect("count"), 1);
        // An appeal's restore stands the words again.
        store.restore_comment("post-2").expect("restore");
        assert_eq!(store.comment_count("biz:US:FL:1").expect("count"), 2);
        // A comment on a thread that does not stand refuses.
        let err = store
            .record_comment(&accounts, "biz:US:FL:2", "ada", "post-3", false, 102)
            .expect_err("no thread");
        assert_eq!(err, "That business has no thread standing.");
    }

    #[test]
    fn the_store_refuses_a_family_speaker_in_its_own_words() {
        let (_dir, store) = fixture_store();
        let (_adir, accounts) = fixture_accounts();
        let err = store
            .found_and_record(
                &accounts,
                "biz:US:FL:1",
                "topic-1",
                "kiddo",
                "Sunrise Bakery",
                "gers-1",
                "post-1",
                false,
                100,
            )
            .expect_err("family refused");
        assert_eq!(err, FAMILY_WORDS);
        assert!(store.thread("biz:US:FL:1").expect("read").is_none());
    }

    #[test]
    fn a_pre_directory_store_file_loads_as_an_empty_directory() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let path = dir.path().join(DIRECTORY_FILE);
        std::fs::write(&path, "{}").expect("write legacy file");
        let store = DirectoryStore::load_from_path(path).expect("legacy load");
        assert!(store.thread("biz:US:FL:1").expect("read").is_none());
        assert_eq!(store.comment_count("biz:US:FL:1").expect("count"), 0);
    }
}
