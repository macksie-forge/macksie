//! PLACES — the Commons world tree (COMMONS-WORLD.md, Slice 1:
//! the lit path).
//!
//! The skeleton is the World Pack: a gzipped JSON-Lines tree of
//! every place GeoNames knows (449,971 nodes in world-v2026.1),
//! generated once by Slice 0 and shelved beside the nav packs.
//! It is READ-ONLY data — structure, never member data — loaded
//! once at boot from `CoreConfig::world_pack_path` and held in
//! memory. A house with no pack shelved is not broken: the
//! places roads answer one plain sentence ([`NOT_SHELVED`]) and
//! everything else in the Core is unaffected.
//!
//! Activity is local and small: `place-activations.json` (0600,
//! tmp+rename through the atomic private-file helper) holds one
//! record per place this house's members have declared — who
//! declared it home, who declared it roots or road, when it first
//! woke, and whether it stands dormant. A place's record and its
//! board are NEVER deleted: when the last member leaves, the
//! place goes dormant and waits with its history intact (§5.4).
//!
//! Waking (§5): any declaration wakes a place — home is simply
//! the usual road in. The first declarer is the first light. A
//! lit place lights its whole ancestor path: the ancestors carry
//! no members of their own, but they are on a lit path, and the
//! room reading says so in those words. The state words are the
//! design's own: dark, first light (1 member), hearth (2–8),
//! village (9–32), chapter (33–332), city in full (333+), and
//! dormant for a place that woke and emptied.
//!
//! The people shelf (§4.2): a place shows its member COUNT as a
//! number, always — and names nobody. Below 33 members the shelf
//! is counts only; at and above 33 it may list the butterflies of
//! members who chose to be listed, and no member has a listing
//! switch yet, so the listed shelf stands honestly empty. A
//! member's posts carry their name (that is what a name is for);
//! the tree never assembles a roster.
//!
//! A member's declared places also ride the existing placement
//! record (the seed placement in `seeds.rs`, extended
//! additively): the declare road mirrors the declaration there
//! whenever the member holds a completed placement, so the
//! door's record and the tree's record agree. This store is the
//! tree's own truth — it serves founders, who hold no seed set,
//! exactly as it serves the entered.
//!
//! Family accounts (KIDS-MODE.md): the Commons is not in the
//! family version's room table, and a kid's leaf is their
//! family's business alone — so a family account is refused at
//! declare with [`FAMILY_WORDS`], and place READING follows the
//! grown-up roads like any member's reading.
//!
//! Slice 2 (the petitions + the Scroll's raised hands): a
//! place the pack does not hold can be PETITIONED for — any
//! member proposes a name under a parent the tree holds, and a
//! seated member of the Round Table (never the proposer)
//! decides it: place it, and the place is planted on the served
//! tree as `{parent}:local:{slug}` and recorded in the overlay
//! artifact (`place-overlay.jsonl`) beside the petitions store
//! (`place-petitions.json`); decline it, and the record stands
//! with the Table's words. The pack itself is never rewritten —
//! planted places are this house's amendment, re-applied to the
//! freshly loaded tree at every boot from the petitions store.
//! The served tree is therefore held behind a lock: readers
//! take the read guard, a placement takes the write guard, and
//! the lock order everywhere is tree first, then store locks.
//!
//! The Scroll's raised hands are the pressure valve's read
//! side: the entrance counts, per place name, the hands raised
//! for places the tree does not hold, and the tree and room
//! readings carry the count for the place being read. The Core
//! only reads them — cached five minutes in [`ScrollHands`],
//! and a failed refresh answers from the old cache rather than
//! inventing a number.
//!
//! The Scroll's waiting list is the founder-side read of the same
//! Scroll: who is actually waiting (name, place, when), cached
//! five minutes in [`ScrollWaiting`]. Again the Core only reads —
//! it never raises a hand and never writes to the Scroll — and a
//! sick or refusing entrance keeps the last good rows answering.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const PLACES_FILE: &str = "place-activations.json";

/// The one plain sentence the places roads answer when this
/// house holds no World Pack: the world is not shelved here yet,
/// and nothing else in the house is affected.
pub const NOT_SHELVED: &str =
    "The world is not shelved on this house yet. The places are not here to walk.";

/// The one plain sentence a family account is answered with at
/// declare (see the module note): the Commons is not a room of
/// the family version, and a kid's places stay inside the family.
pub const FAMILY_WORDS: &str =
    "A family member's places stay inside the family. The family version has no place declaring.";

/// Crestview's place id in the World Pack — the founding place,
/// whose Benevolence board (B1) stands recorded against it.
pub const CRESTVIEW_PLACE_ID: &str = "pl:US:FL:Okaloosa:4152311";

/// The most places one member may declare (§4.1: home, roots,
/// road — three declared places maximum; belonging everywhere
/// is belonging nowhere).
pub const MAX_DECLARED_PLACES: usize = 3;

// ----------------------------------------------------------------
// The skeleton (World Pack, read-only)
// ----------------------------------------------------------------

/// One node of the place tree. Lean on purpose: the pack holds
/// 449,971 of these. The dataset's population, coordinates, and
/// alternate names stay in the pack file — the tree never
/// displays dataset population (§2.1), and the room needs only
/// the name, the level, and the way up.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceNode {
    pub id: String,
    pub name: String,
    /// Index into `WorldTree::nodes`; `None` only for Earth.
    pub parent: Option<usize>,
    pub level: u8,
    /// A retired GeoNames id kept as a dark, doorless stub so
    /// old references never dangle (§2.5).
    pub retired: bool,
}

/// The World Pack skeleton, held in memory: the nodes, an
/// id → index map, and a children index built once at load.
pub struct WorldTree {
    nodes: Vec<PlaceNode>,
    index: HashMap<String, usize>,
    children: Vec<Vec<usize>>,
    pub pack_version: String,
}

/// One node line of the pack stream (compact keys per the
/// BUILD-RECORD: i=id, p=parent id, l=level, n=name, r=retired).
#[derive(Deserialize)]
struct PackNodeLine {
    i: String,
    #[serde(default)]
    p: Option<String>,
    #[serde(default)]
    l: u8,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    r: Option<bool>,
}

impl WorldTree {
    /// Load the pack at `path` (gzipped JSON-Lines). Any failure
    /// — missing file, bad gzip, a line that does not parse — is
    /// an error the CALLER turns into "not shelved"; loading the
    /// world is never a boot failure for the house.
    pub fn load(path: &Path) -> AppResult<Self> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        Self::from_gz_bytes(&bytes)
    }

    /// Build the tree from the pack's gzipped bytes (the unit
    /// tests fabricate small packs in exactly this format).
    pub fn from_gz_bytes(bytes: &[u8]) -> AppResult<Self> {
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut text = String::new();
        decoder
            .read_to_string(&mut text)
            .map_err(|error| format!("Could not unpack the World Pack: {error}"))?;
        Self::from_jsonl(&text)
    }

    fn from_jsonl(text: &str) -> AppResult<Self> {
        let mut pack_version = String::new();
        let mut raw: Vec<PackNodeLine> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            // Line 1 is the header object: it carries `format`
            // and `pack_version` and no node id.
            let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
                format!("Could not parse World Pack line {}: {error}", index + 1)
            })?;
            if value.get("format").is_some() {
                pack_version = value
                    .get("pack_version")
                    .and_then(|version| version.as_str())
                    .unwrap_or("")
                    .to_string();
                continue;
            }
            let node: PackNodeLine = serde_json::from_value(value).map_err(|error| {
                format!("Could not parse World Pack line {}: {error}", index + 1)
            })?;
            raw.push(node);
        }
        if raw.is_empty() {
            return Err("The World Pack holds no places.".to_string());
        }
        let mut index: HashMap<String, usize> = HashMap::with_capacity(raw.len());
        let mut nodes: Vec<PlaceNode> = Vec::with_capacity(raw.len());
        for line in &raw {
            index.insert(line.i.clone(), nodes.len());
            nodes.push(PlaceNode {
                id: line.i.clone(),
                name: line.n.clone().unwrap_or_default(),
                parent: None,
                level: line.l,
                retired: line.r.unwrap_or(false),
            });
        }
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for (child, line) in raw.iter().enumerate() {
            if let Some(parent_id) = &line.p {
                let parent = index.get(parent_id).copied().ok_or_else(|| {
                    format!(
                        "World Pack place {} names a parent that is not in the pack",
                        line.i
                    )
                })?;
                nodes[child].parent = Some(parent);
                children[parent].push(child);
            }
        }
        Ok(Self {
            nodes,
            index,
            children,
            pack_version,
        })
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The node for a place id, if the pack holds it.
    pub fn get(&self, place_id: &str) -> Option<&PlaceNode> {
        self.index.get(place_id).map(|&index| &self.nodes[index])
    }

    pub fn contains(&self, place_id: &str) -> bool {
        self.index.contains_key(place_id)
    }

    /// Plant a node onto the tree (Slice 2: a place petition
    /// the Table decided to place). Appends the node under its
    /// parent, indexes it, and hangs it in the parent's
    /// children. `false` when the id already stands or the
    /// parent is missing — the petition decision checks both
    /// first, so a false here means tree and petition disagree.
    pub fn insert_planted(&mut self, id: &str, parent_id: &str, name: &str, level: u8) -> bool {
        if self.index.contains_key(id) {
            return false;
        }
        let Some(&parent) = self.index.get(parent_id) else {
            return false;
        };
        let index = self.nodes.len();
        self.index.insert(id.to_string(), index);
        self.nodes.push(PlaceNode {
            id: id.to_string(),
            name: name.to_string(),
            parent: Some(parent),
            level,
            retired: false,
        });
        self.children.push(Vec::new());
        self.children[parent].push(index);
        true
    }

    /// The node's children, in pack order.
    pub fn children_of(&self, place_id: &str) -> Vec<&PlaceNode> {
        match self.index.get(place_id) {
            Some(&index) => self.children[index]
                .iter()
                .map(|&child| &self.nodes[child])
                .collect(),
            None => Vec::new(),
        }
    }

    /// The ancestor chain above a place, root-first, excluding
    /// the place itself: Crestview answers Earth, North
    /// America, United States, Florida, Okaloosa County.
    pub fn ancestors_of(&self, place_id: &str) -> Vec<&PlaceNode> {
        let mut chain = Vec::new();
        let mut current = self.get(place_id).and_then(|node| node.parent);
        while let Some(index) = current {
            let node = &self.nodes[index];
            chain.push(node);
            current = node.parent;
        }
        chain.reverse();
        chain
    }

    /// The full chain including the place itself, root-first.
    pub fn chain_of(&self, place_id: &str) -> Vec<&PlaceNode> {
        let mut chain = self.ancestors_of(place_id);
        if let Some(node) = self.get(place_id) {
            chain.push(node);
        }
        chain
    }

    /// Whether `ancestor` is `place` itself or stands above it
    /// on the tree (the inheritance test of §4.1: belonging to
    /// Crestview is belonging to Florida).
    pub fn is_ancestor_or_self(&self, ancestor: &str, place: &str) -> bool {
        let mut current = self.get(place);
        while let Some(node) = current {
            if node.id == ancestor {
                return true;
            }
            current = node.parent.and_then(|index| self.nodes.get(index));
        }
        false
    }
}

// ----------------------------------------------------------------
// Activations (this house's activity on the tree)
// ----------------------------------------------------------------

/// One place's activation record. `members` are the names who
/// declared the place HOME; `roots` and `road` hold the names
/// who declared it as their roots or their road. The record is
/// never deleted: when its last declarer leaves it stands
/// `dormant`, its board and history intact (§5.4).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PlaceActivation {
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub road: Vec<String>,
    /// The first waking, ever. A place that sleeps and wakes
    /// again keeps its first waking — a town that slept is not
    /// a town that never was.
    #[serde(default)]
    pub woken_at: Option<u64>,
    #[serde(default)]
    pub dormant: bool,
    /// The place board's Plaza topic id (the boards machinery,
    /// kind "place": the board's address is the place id, and
    /// this is the topic that carries its posts). Set when the
    /// board is founded at the waking; never cleared.
    #[serde(default)]
    pub board_topic_id: Option<String>,
}

impl PlaceActivation {
    /// Every member who belongs to the place by any declaration,
    /// each once, home first.
    pub fn declarers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in self.members.iter().chain(&self.roots).chain(&self.road) {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        out
    }

    pub fn member_count(&self) -> usize {
        self.declarers().len()
    }

    fn remove_member(&mut self, member: &str) {
        self.members.retain(|name| name != member);
        self.roots.retain(|name| name != member);
        self.road.retain(|name| name != member);
    }
}

/// A member's declared places: one home (required), and the
/// roots and road lists (either may be empty; the three lists
/// together hold at most [`MAX_DECLARED_PLACES`] places).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DeclaredPlaces {
    pub home: String,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub road: Vec<String>,
    pub declared_at: u64,
}

impl DeclaredPlaces {
    /// Every declared place id, home first, each once.
    pub fn all(&self) -> Vec<String> {
        let mut out = vec![self.home.clone()];
        for id in self.roots.iter().chain(&self.road) {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
        out
    }

    /// The member's leaf under their home place (§4.3):
    /// `pl:<place-id>/@<name>`.
    pub fn leaf(&self, member: &str) -> String {
        format!("{}/@{}", self.home, member)
    }
}

/// What a declare did: the declaration as it now stands, the
/// places this declaration newly woke (the road writes each one
/// a waking stone), and the places it left dormant.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclareOutcome {
    pub declared: DeclaredPlaces,
    pub newly_woken: Vec<String>,
    pub went_dormant: Vec<String>,
}

/// The place's light, in the design's words (§5.1 + §5.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceLight {
    /// No members, not on a lit path.
    Dark,
    /// Woke once, now empty. The room persists.
    Dormant,
    /// Has members of its own: the tier word rides alongside.
    Lit,
    /// No members of its own, but a descendant is lit: this
    /// place is on a lit path.
    OnLitPath,
}

impl PlaceLight {
    /// The coarse state word the room answers: dark | lit |
    /// dormant. A place on a lit path is lit — its path is lit —
    /// and `light` carries the finer word.
    pub fn state(&self) -> &'static str {
        match self {
            PlaceLight::Dark => "dark",
            PlaceLight::Dormant => "dormant",
            PlaceLight::Lit | PlaceLight::OnLitPath => "lit",
        }
    }

    /// The fine word: for a lit place, its §5.1 tier by member
    /// count (first light / hearth / village / chapter / city
    /// in full); for a place on a lit path, those words.
    pub fn word(&self, member_count: usize) -> &'static str {
        match self {
            PlaceLight::Dark => "dark",
            PlaceLight::Dormant => "dormant",
            PlaceLight::OnLitPath => "on a lit path",
            PlaceLight::Lit => tier_word(member_count),
        }
    }
}

/// The §5.1 tier for a lit place, by the members belonging to
/// it: 1 first light, 2–8 hearth, 9–32 village, 33–332
/// chapter, 333+ city in full.
pub fn tier_word(member_count: usize) -> &'static str {
    match member_count {
        0 => "dark",
        1 => "first light",
        2..=8 => "hearth",
        9..=32 => "village",
        33..=332 => "chapter",
        _ => "city in full",
    }
}

type PlacesData = BTreeMap<String, PlaceActivation>;

/// File-backed store for place activations: one JSON file
/// holding `{place_id: activation}`, 0600, tmp+rename.
pub struct PlacesStore {
    path: PathBuf,
    data: Mutex<PlacesData>,
}

pub fn load_places_store(base_dir: Option<&Path>) -> AppResult<PlacesStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    PlacesStore::load_from_path(dir.join(PLACES_FILE))
}

impl PlacesStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: PlacesData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            if bytes.is_empty() {
                PlacesData::default()
            } else {
                serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not parse the places store: {error}"))?
            }
        } else {
            PlacesData::default()
        };
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn save(&self, data: &PlacesData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the places store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, PlacesData>> {
        self.data
            .lock()
            .map_err(|_| "Places lock failed".to_string())
    }

    /// One place's activation record, if this house holds one.
    pub fn activation(&self, place_id: &str) -> AppResult<Option<PlaceActivation>> {
        Ok(self.lock()?.get(place_id).cloned())
    }

    /// A member's declared places, derived from the activation
    /// records (the home list names the home; the roots and
    /// road lists name the rest). `None` when the member has
    /// declared nothing on this house.
    pub fn declared_for(&self, member: &str) -> AppResult<Option<DeclaredPlaces>> {
        let data = self.lock()?;
        let mut home: Option<String> = None;
        let mut roots: Vec<String> = Vec::new();
        let mut road: Vec<String> = Vec::new();
        let mut declared_at = 0;
        for (place_id, activation) in data.iter() {
            if activation.members.iter().any(|name| name == member) {
                home = Some(place_id.clone());
                declared_at = declared_at.max(activation.woken_at.unwrap_or(0));
            }
            if activation.roots.iter().any(|name| name == member) {
                roots.push(place_id.clone());
            }
            if activation.road.iter().any(|name| name == member) {
                road.push(place_id.clone());
            }
        }
        Ok(home.map(|home| DeclaredPlaces {
            home,
            roots,
            road,
            declared_at,
        }))
    }

    /// The set of places on a lit path: every lit place plus
    /// every ancestor of every lit place (§5.2's path lighting,
    /// derived — the activations are few, the walking is cheap).
    pub fn lit_path(&self, tree: &WorldTree) -> AppResult<HashSet<String>> {
        let data = self.lock()?;
        let mut lit: HashSet<String> = HashSet::new();
        for (place_id, activation) in data.iter() {
            if activation.dormant || activation.member_count() == 0 {
                continue;
            }
            lit.insert(place_id.clone());
            for ancestor in tree.ancestors_of(place_id) {
                lit.insert(ancestor.id.clone());
            }
        }
        Ok(lit)
    }

    /// A place's light, read against the tree and the lit path.
    pub fn light(&self, tree: &WorldTree, place_id: &str) -> AppResult<(PlaceLight, usize)> {
        let activation = self.activation(place_id)?;
        let count = activation
            .as_ref()
            .map(|record| record.member_count())
            .unwrap_or(0);
        if let Some(record) = &activation {
            if record.dormant {
                return Ok((PlaceLight::Dormant, 0));
            }
            if count > 0 {
                return Ok((PlaceLight::Lit, count));
            }
        }
        if self.lit_path(tree)?.contains(place_id) {
            return Ok((PlaceLight::OnLitPath, 0));
        }
        Ok((PlaceLight::Dark, 0))
    }

    /// Whether a member belongs to a place: they declared it
    /// (any kind), or it is an ancestor of a place they declared
    /// (§4.1 — ancestors are automatic).
    pub fn belongs(&self, tree: &WorldTree, member: &str, place_id: &str) -> AppResult<bool> {
        let declared = match self.declared_for(member)? {
            Some(declared) => declared,
            None => return Ok(false),
        };
        Ok(declared
            .all()
            .iter()
            .any(|declared_id| tree.is_ancestor_or_self(place_id, declared_id)))
    }

    /// Declare a member's places. Every id is validated against
    /// the pack first — an id the tree does not hold (or a
    /// retired stub) refuses the whole declaration and writes
    /// nothing. The member's old declaration is lifted whole and
    /// the new one laid down: places the member was the last
    /// declarer of go dormant, never deleted; places gaining
    /// their first declarer (or waking from dormancy) are
    /// reported in `newly_woken` for the road to stone.
    pub fn declare(
        &self,
        tree: &WorldTree,
        member: &str,
        home: &str,
        roots: &[String],
        road: &[String],
        now: u64,
    ) -> AppResult<DeclareOutcome> {
        let declared = DeclaredPlaces {
            home: home.to_string(),
            roots: roots.to_vec(),
            road: road.to_vec(),
            declared_at: now,
        };
        let wanted = declared.all();
        if wanted.len() > MAX_DECLARED_PLACES {
            return Err(format!(
                "A member declares at most {MAX_DECLARED_PLACES} places: a home, roots, and a road. Belonging everywhere is belonging nowhere."
            ));
        }
        for place_id in &wanted {
            match tree.get(place_id) {
                None => {
                    return Err(format!(
                        "That place is not on the tree: {place_id}. The declaration names places the World Pack holds."
                    ));
                }
                Some(node) if node.retired => {
                    return Err(format!(
                        "That place has retired from the tree: {place_id}. Its room is a stub, and no one declares a stub home."
                    ));
                }
                _ => {}
            }
        }

        let mut data = self.lock()?;
        // Lift the old declaration whole.
        let mut went_dormant: Vec<String> = Vec::new();
        for (place_id, activation) in data.iter_mut() {
            let before = activation.member_count();
            activation.remove_member(member);
            if before > 0 && activation.member_count() == 0 && !activation.dormant {
                activation.dormant = true;
                went_dormant.push(place_id.clone());
            }
        }
        // Lay the new one down.
        let mut newly_woken: Vec<String> = Vec::new();
        let place_in = |data: &mut PlacesData,
                        place_id: &str,
                        list: fn(&mut PlaceActivation) -> &mut Vec<String>,
                        newly_woken: &mut Vec<String>| {
            let activation = data.entry(place_id.to_string()).or_default();
            let was_dormant = activation.dormant;
            let was_empty = activation.member_count() == 0;
            if activation.woken_at.is_none() {
                activation.woken_at = Some(now);
            }
            activation.dormant = false;
            let names = list(activation);
            if !names.iter().any(|name| name == member) {
                names.push(member.to_string());
            }
            if (was_empty || was_dormant) && !newly_woken.contains(&place_id.to_string()) {
                newly_woken.push(place_id.to_string());
            }
        };
        place_in(&mut data, home, |a| &mut a.members, &mut newly_woken);
        for place_id in roots {
            place_in(&mut data, place_id, |a| &mut a.roots, &mut newly_woken);
        }
        for place_id in road {
            place_in(&mut data, place_id, |a| &mut a.road, &mut newly_woken);
        }
        self.save(&data)?;
        Ok(DeclareOutcome {
            declared,
            newly_woken,
            went_dormant,
        })
    }

    /// Record the place board's Plaza topic id on a place's
    /// activation (the board is founded once, at the waking or
    /// at the first reading that finds it missing).
    pub fn set_board_topic(&self, place_id: &str, topic_id: &str) -> AppResult<()> {
        let mut data = self.lock()?;
        let activation = data.entry(place_id.to_string()).or_default();
        activation.board_topic_id = Some(topic_id.to_string());
        self.save(&data)
    }
}

// ----------------------------------------------------------------
// Place petitions (Slice 2: places the pack does not hold)
// ----------------------------------------------------------------

pub const PETITIONS_FILE: &str = "place-petitions.json";
pub const OVERLAY_FILE: &str = "place-overlay.jsonl";

/// The name a place is compared by: lowercase, trimmed, every
/// run of whitespace folded to one space. Sibling checks,
/// duplicate-petition checks, and the Scroll's hand counts all
/// compare by this shape, so "Fort  Walton Beach", "fort walton
/// beach", and " Fort Walton Beach " are one name.
pub fn normalize_place_name(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The slug a planted place's id carries, folded from its name:
/// lowercase ASCII alphanumerics kept, every other run folds to
/// a single '-', leading and trailing '-' trimmed. May come
/// back empty (a name of pure punctuation) — the caller then
/// falls back to `place-{petition id}`.
pub fn place_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(ch.to_ascii_lowercase());
        } else {
            pending_dash = true;
        }
    }
    slug
}

/// One place petition: a member asks the Table for a place the
/// tree does not hold, under a parent it does. The record is
/// never deleted: decided petitions stand with the decider,
/// the day, and the Table's words, and a placed petition
/// carries the id and level it was planted at.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlacePetition {
    pub id: u64,
    /// The name as proposed, trimmed.
    pub name: String,
    pub parent_id: String,
    pub by: String,
    pub proposed_at: u64,
    /// "open" | "placed" | "declined".
    pub status: String,
    #[serde(default)]
    pub decided_by: Option<String>,
    #[serde(default)]
    pub decided_at: Option<u64>,
    #[serde(default)]
    pub decision_words: Option<String>,
    /// The planted place's id, set at placement.
    #[serde(default)]
    pub place_id: Option<String>,
    /// The planted place's level, set at placement.
    #[serde(default)]
    pub place_level: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct PlacePetitionsData {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    petitions: Vec<PlacePetition>,
}

/// One placed petition as the boot derivation reads it: the
/// node to re-plant on the freshly loaded tree, in petition
/// id order.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantedPlace {
    pub place_id: String,
    pub parent_id: String,
    pub name: String,
    pub level: u8,
    pub by: String,
    pub decided_at: u64,
    pub petition_id: u64,
}

/// File-backed store for place petitions: one JSON file
/// holding `{next_id, petitions}`, 0600, tmp+rename.
pub struct PlacePetitionsStore {
    path: PathBuf,
    data: Mutex<PlacePetitionsData>,
}

pub fn load_place_petitions_store(base_dir: Option<&Path>) -> AppResult<PlacePetitionsStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    PlacePetitionsStore::load_from_path(dir.join(PETITIONS_FILE))
}

impl PlacePetitionsStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let mut data: PlacePetitionsData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            if bytes.is_empty() {
                PlacePetitionsData::default()
            } else {
                serde_json::from_slice(&bytes).map_err(|error| {
                    format!("Could not parse the place petitions store: {error}")
                })?
            }
        } else {
            PlacePetitionsData::default()
        };
        if data.next_id == 0 {
            data.next_id = data
                .petitions
                .iter()
                .map(|petition| petition.id)
                .max()
                .unwrap_or(0)
                + 1;
        }
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn save(&self, data: &PlacePetitionsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the place petitions store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, PlacePetitionsData>> {
        self.data
            .lock()
            .map_err(|_| "Place petitions lock failed".to_string())
    }

    /// Every petition on the record, in the order proposed.
    pub fn petitions(&self) -> AppResult<Vec<PlacePetition>> {
        Ok(self.lock()?.petitions.clone())
    }

    /// One petition by its number, if it stands.
    pub fn get(&self, id: u64) -> AppResult<Option<PlacePetition>> {
        Ok(self
            .lock()?
            .petitions
            .iter()
            .find(|petition| petition.id == id)
            .cloned())
    }

    /// Propose a place under a parent the tree holds. The
    /// validations run in their spoken order and each refusal
    /// is the plain sentence the road answers with; a refused
    /// petition writes nothing.
    pub fn propose(
        &self,
        tree: &WorldTree,
        member: &str,
        name: &str,
        parent_id: &str,
        now: u64,
    ) -> AppResult<PlacePetition> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(
                "The petition names no place. A petition carries the name of the place that is missing."
                    .to_string(),
            );
        }
        if name.chars().count() > 80 {
            return Err("That name is too long for a place. Eighty letters at most.".to_string());
        }
        let parent = tree.get(parent_id).ok_or_else(|| {
            format!(
                "That parent place is not on the tree: {parent_id}. A new place hangs from a place the tree holds."
            )
        })?;
        if parent.retired {
            return Err(format!(
                "That place has retired from the tree: {parent_id}. Nothing new hangs from a retired place."
            ));
        }
        let parent_name = parent.name.clone();
        let normalized = normalize_place_name(&name);
        if tree
            .children_of(parent_id)
            .iter()
            .any(|child| normalize_place_name(&child.name) == normalized)
        {
            return Err(format!(
                "That place already stands under {parent_name}. It is not missing."
            ));
        }
        let mut data = self.lock()?;
        if data.petitions.iter().any(|petition| {
            petition.status == "open"
                && petition.parent_id == parent_id
                && normalize_place_name(&petition.name) == normalized
        }) {
            return Err(format!(
                "That place is already asked for under {parent_name}. Its petition stands open before the Table."
            ));
        }
        let id = data.next_id.max(1);
        data.next_id = id + 1;
        let petition = PlacePetition {
            id,
            name,
            parent_id: parent_id.to_string(),
            by: member.to_string(),
            proposed_at: now,
            status: "open".to_string(),
            decided_by: None,
            decided_at: None,
            decision_words: None,
            place_id: None,
            place_level: None,
        };
        data.petitions.push(petition.clone());
        self.save(&data)?;
        Ok(petition)
    }

    /// Decide a petition: "place" plants the place on the tree
    /// (the caller holds the tree's write guard) at
    /// `{parent_id}:local:{slug}` one level below its parent;
    /// "decline" plants nothing. Either way the decision —
    /// decider, day, and the Table's words (trimmed, empty is
    /// no words) — is stamped on the record.
    pub fn decide(
        &self,
        tree: &mut WorldTree,
        id: u64,
        decider: &str,
        decision: &str,
        words: Option<&str>,
        now: u64,
    ) -> AppResult<PlacePetition> {
        let mut data = self.lock()?;
        let position = data
            .petitions
            .iter()
            .position(|petition| petition.id == id)
            .ok_or_else(|| "No petition by that number stands.".to_string())?;
        if data.petitions[position].status != "open" {
            return Err("That petition has already been decided.".to_string());
        }
        if decision != "place" && decision != "decline" {
            return Err(
                "A petition is decided one of two ways: place it, or decline it.".to_string(),
            );
        }
        let words = words
            .map(str::trim)
            .filter(|words| !words.is_empty())
            .map(str::to_string);
        if decision == "place" {
            let (parent_id, name) = {
                let petition = &data.petitions[position];
                (petition.parent_id.clone(), petition.name.clone())
            };
            let parent = tree.get(&parent_id).ok_or_else(|| {
                format!(
                    "That parent place is not on the tree: {parent_id}. A new place hangs from a place the tree holds."
                )
            })?;
            let level = parent.level + 1;
            let slug = {
                let folded = place_slug(&name);
                if folded.is_empty() {
                    format!("place-{id}")
                } else {
                    folded
                }
            };
            let base_id = format!("{parent_id}:local:{slug}");
            let mut place_id = base_id.clone();
            let mut suffix = 2;
            while tree.contains(&place_id) {
                place_id = format!("{base_id}-{suffix}");
                suffix += 1;
            }
            if !tree.insert_planted(&place_id, &parent_id, &name, level) {
                return Err("The place could not be planted on the tree.".to_string());
            }
            let petition = &mut data.petitions[position];
            petition.place_id = Some(place_id);
            petition.place_level = Some(level);
            petition.status = "placed".to_string();
        } else {
            data.petitions[position].status = "declined".to_string();
        }
        let petition = &mut data.petitions[position];
        petition.decided_by = Some(decider.to_string());
        petition.decided_at = Some(now);
        petition.decision_words = words;
        let decided = petition.clone();
        self.save(&data)?;
        Ok(decided)
    }

    /// The placed petitions in id order, as the nodes the boot
    /// derivation re-plants on the freshly loaded tree.
    pub fn planted_nodes(&self) -> AppResult<Vec<PlantedPlace>> {
        let data = self.lock()?;
        let mut planted: Vec<PlantedPlace> = data
            .petitions
            .iter()
            .filter(|petition| petition.status == "placed")
            .filter_map(|petition| {
                Some(PlantedPlace {
                    place_id: petition.place_id.clone()?,
                    parent_id: petition.parent_id.clone(),
                    name: petition.name.clone(),
                    level: petition.place_level?,
                    by: petition.by.clone(),
                    decided_at: petition.decided_at.unwrap_or(petition.proposed_at),
                    petition_id: petition.id,
                })
            })
            .collect();
        planted.sort_by_key(|node| node.petition_id);
        Ok(planted)
    }

    /// Rewrite the overlay artifact whole from the planted
    /// nodes: a header line naming the pack it amends, then one
    /// compact-key line per planted place, in the pack's own
    /// habit. The artifact always matches the store — it is a
    /// derivation, never a second truth.
    pub fn write_overlay_artifact(&self, dir: &Path, base_pack_version: &str) -> AppResult<()> {
        let nodes = self.planted_nodes()?;
        let mut lines = vec![
            serde_json::json!({
                "format": "macksie-world-overlay",
                "format_version": 1,
                "base_pack_version": base_pack_version,
                "amendments": nodes.len(),
            })
            .to_string(),
        ];
        for node in &nodes {
            lines.push(
                serde_json::json!({
                    "i": node.place_id,
                    "p": node.parent_id,
                    "l": node.level,
                    "n": node.name,
                    "planted": true,
                    "by": node.by,
                    "at": node.decided_at,
                    "petition": node.petition_id,
                })
                .to_string(),
            );
        }
        write_private_file_atomic(&dir.join(OVERLAY_FILE), format!("{}\n", lines.join("\n")))
    }

    /// Write the overlay artifact beside this store's own file.
    pub fn write_overlay_beside(&self, base_pack_version: &str) -> AppResult<()> {
        let dir = self
            .path
            .parent()
            .ok_or_else(|| "The place petitions store has no home directory.".to_string())?
            .to_path_buf();
        self.write_overlay_artifact(&dir, base_pack_version)
    }
}

// ----------------------------------------------------------------
// The Scroll's raised hands (Slice 2: the pressure valve, read side)
// ----------------------------------------------------------------

/// How long a fetched hand count stands before the next
/// reading refreshes it: five minutes.
pub const SCROLL_HANDS_TTL: u64 = 300;

#[derive(Default)]
struct ScrollHandsCache {
    /// The `now` of the last successful fetch; 0 = never.
    fetched_at: u64,
    counts: HashMap<String, usize>,
}

/// The Core's cache of the Scroll's raised hands: how many
/// hands the entrance has counted for each place name the tree
/// does not hold. The Core only reads — it never raises a hand
/// and never writes one back. A failed refresh keeps the old
/// cache and answers from it; no base configured answers 0.
pub struct ScrollHands {
    cache: Mutex<ScrollHandsCache>,
    client: reqwest::Client,
}

impl Default for ScrollHands {
    fn default() -> Self {
        Self {
            cache: Mutex::new(ScrollHandsCache::default()),
            client: reqwest::Client::new(),
        }
    }
}

impl ScrollHands {
    pub fn new() -> Self {
        Self::default()
    }

    /// The hands raised for a place name, by its normalized
    /// shape. Refreshes from `{base}/api/v1/scroll/hands` when
    /// the cache is older than [`SCROLL_HANDS_TTL`] (or was
    /// never fetched); the fetch time is stamped only on
    /// success, so a sick entrance is retried on the next
    /// reading while its last good counts keep answering.
    pub async fn count_for(&self, base: Option<&str>, place_name: &str, now: u64) -> usize {
        let Some(base) = base else {
            return 0;
        };
        let stale = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.fetched_at == 0 || now.saturating_sub(cache.fetched_at) > SCROLL_HANDS_TTL
        };
        if stale {
            let url = format!("{}/api/v1/scroll/hands", base.trim_end_matches('/'));
            if let Ok(response) = self.client.get(url).send().await {
                if let Ok(value) = response.json::<serde_json::Value>().await {
                    if let Some(hands) = value.get("hands").and_then(|hands| hands.as_array()) {
                        let mut counts: HashMap<String, usize> = HashMap::new();
                        for hand in hands {
                            let place = hand.get("place").and_then(|place| place.as_str());
                            let count = hand.get("count").and_then(|count| count.as_u64());
                            if let (Some(place), Some(count)) = (place, count) {
                                *counts.entry(normalize_place_name(place)).or_insert(0) +=
                                    count as usize;
                            }
                        }
                        let mut cache = self
                            .cache
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        cache.counts = counts;
                        cache.fetched_at = now;
                    }
                }
            }
        }
        let cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache
            .counts
            .get(&normalize_place_name(place_name))
            .copied()
            .unwrap_or(0)
    }
}

// ----------------------------------------------------------------
// The Scroll's waiting list (Invite's founder-side read)
// ----------------------------------------------------------------

/// How long a fetched waiting list stands before the next
/// reading refreshes it: five minutes, the same window the hand
/// counts keep ([`SCROLL_HANDS_TTL`]) — one patience for both
/// reads of the same Scroll.
pub const SCROLL_WAITING_TTL: u64 = SCROLL_HANDS_TTL;

/// One person waiting on the Scroll: the name they gave, the
/// place they gave (empty when they gave none), and when they
/// asked, kept as the entrance's own string. No contact details
/// ever travel on this road, so none are held here.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ScrollWaitingRow {
    pub name: String,
    pub place: String,
    pub created_at: String,
}

#[derive(Default)]
struct ScrollWaitingCache {
    /// The `now` of the last successful fetch; 0 = never.
    fetched_at: u64,
    rows: Vec<ScrollWaitingRow>,
}

/// The Core's cache of who is waiting on the Scroll, newest
/// first, as the entrance lists them. Like [`ScrollHands`], the
/// Core only reads — it never raises a hand and never writes
/// anything to the Scroll. Unlike the open hand counts, this road
/// is credential-gated: the entrance answers it only to the
/// bridge credential, which is sent when the Core has one. A
/// failed refresh (a refusal included) keeps the old rows and
/// answers from them; no base configured answers an empty list.
pub struct ScrollWaiting {
    cache: Mutex<ScrollWaitingCache>,
    client: reqwest::Client,
}

impl Default for ScrollWaiting {
    fn default() -> Self {
        Self {
            cache: Mutex::new(ScrollWaitingCache::default()),
            client: reqwest::Client::new(),
        }
    }
}

impl ScrollWaiting {
    pub fn new() -> Self {
        Self::default()
    }

    /// The people waiting, newest first. Refreshes from
    /// `{base}/api/v1/scroll/waiting` when the cache is older
    /// than [`SCROLL_WAITING_TTL`] (or was never fetched),
    /// presenting `Authorization: Bearer <bridge_key>` when a key
    /// is given and nothing otherwise. The fetch time is stamped
    /// only on success, so a sick or refusing entrance is
    /// retried on the next reading while its last good rows keep
    /// answering.
    pub async fn waiting(
        &self,
        base: Option<&str>,
        bridge_key: Option<&str>,
        now: u64,
    ) -> Vec<ScrollWaitingRow> {
        let Some(base) = base else {
            return Vec::new();
        };
        let stale = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.fetched_at == 0 || now.saturating_sub(cache.fetched_at) > SCROLL_WAITING_TTL
        };
        if stale {
            let url = format!("{}/api/v1/scroll/waiting", base.trim_end_matches('/'));
            let mut request = self.client.get(url);
            if let Some(key) = bridge_key {
                request = request.bearer_auth(key);
            }
            if let Ok(response) = request.send().await
                && response.status().is_success()
                && let Ok(value) = response.json::<serde_json::Value>().await
                && let Some(waiting) = value.get("waiting").and_then(|waiting| waiting.as_array())
            {
                let rows: Vec<ScrollWaitingRow> = waiting
                    .iter()
                    .filter_map(|entry| {
                        let name = entry.get("name").and_then(|name| name.as_str())?;
                        let text = |key: &str| {
                            entry
                                .get(key)
                                .and_then(|field| field.as_str())
                                .unwrap_or("")
                                .to_string()
                        };
                        Some(ScrollWaitingRow {
                            name: name.to_string(),
                            place: text("place"),
                            created_at: text("createdAt"),
                        })
                    })
                    .collect();
                let mut cache = self
                    .cache
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                cache.rows = rows;
                cache.fetched_at = now;
            }
        }
        let cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.rows.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use std::io::Write as _;

    /// A small fixture pack in the real pack's format: Earth →
    /// North America → United States → Florida → Okaloosa
    /// County → Crestview, the same chain under Pennsylvania
    /// ending at a far town, and one retired stub.
    fn fixture_tree() -> WorldTree {
        let lines = [
            r#"{"format":"macksie-world-tree","format_version":1,"pack_version":"world-fixture"}"#
                .to_string(),
            r#"{"i":"pl:EARTH","l":0,"n":"Earth"}"#.to_string(),
            r#"{"i":"pl:CONT:NA","p":"pl:EARTH","l":1,"n":"North America"}"#.to_string(),
            r#"{"i":"pl:US","p":"pl:CONT:NA","l":2,"n":"United States"}"#.to_string(),
            r#"{"i":"pl:US:FL","p":"pl:US","l":3,"n":"Florida"}"#.to_string(),
            r#"{"i":"pl:US:FL:Okaloosa","p":"pl:US:FL","l":4,"n":"Okaloosa County"}"#.to_string(),
            r#"{"i":"pl:US:FL:Okaloosa:4152311","p":"pl:US:FL:Okaloosa","l":5,"n":"Crestview"}"#
                .to_string(),
            r#"{"i":"pl:US:PA","p":"pl:US","l":3,"n":"Pennsylvania"}"#.to_string(),
            r#"{"i":"pl:US:PA:Berks","p":"pl:US:PA","l":4,"n":"Berks County"}"#.to_string(),
            r#"{"i":"pl:US:PA:Berks:5209065","p":"pl:US:PA:Berks","l":5,"n":"Robesonia"}"#
                .to_string(),
            r#"{"i":"pl:US:FL:Okaloosa:999999999","r":true}"#.to_string(),
        ];
        let mut encoder = GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder
            .write_all(lines.join("\n").as_bytes())
            .expect("write fixture");
        let bytes = encoder.finish().expect("finish fixture");
        WorldTree::from_gz_bytes(&bytes).expect("fixture tree loads")
    }

    fn fixture_store() -> (tempfile::TempDir, PlacesStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store =
            PlacesStore::load_from_path(dir.path().join(PLACES_FILE)).expect("places store");
        (dir, store)
    }

    const CRESTVIEW: &str = "pl:US:FL:Okaloosa:4152311";
    const ROBESONIA: &str = "pl:US:PA:Berks:5209065";

    #[test]
    fn the_fixture_pack_loads_and_the_chain_resolves() {
        let tree = fixture_tree();
        assert_eq!(tree.pack_version, "world-fixture");
        assert_eq!(tree.len(), 10);
        let chain: Vec<&str> = tree
            .chain_of(CRESTVIEW)
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(
            chain,
            vec![
                "Earth",
                "North America",
                "United States",
                "Florida",
                "Okaloosa County",
                "Crestview"
            ]
        );
        let children: Vec<&str> = tree
            .children_of("pl:US")
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(children, vec!["Florida", "Pennsylvania"]);
        assert!(
            tree.get("pl:US:FL:Okaloosa:999999999")
                .expect("stub")
                .retired
        );
        assert!(tree.get("pl:NOWHERE").is_none());
    }

    #[test]
    fn declaring_home_wakes_the_place_and_lights_its_path() {
        let tree = fixture_tree();
        let (_dir, store) = fixture_store();
        let outcome = store
            .declare(&tree, "ada", CRESTVIEW, &[], &[], 100)
            .expect("declare");
        assert_eq!(outcome.newly_woken, vec![CRESTVIEW.to_string()]);
        assert!(outcome.went_dormant.is_empty());
        // The place itself is lit, first light, one member.
        let (light, count) = store.light(&tree, CRESTVIEW).expect("light");
        assert_eq!(light, PlaceLight::Lit);
        assert_eq!(light.state(), "lit");
        assert_eq!(light.word(count), "first light");
        assert_eq!(count, 1);
        // Exactly its ancestor path lights — no more, no less.
        let path = store.lit_path(&tree).expect("lit path");
        let mut lit: Vec<&str> = path.iter().map(|id| id.as_str()).collect();
        lit.sort();
        assert_eq!(
            lit,
            vec![
                "pl:CONT:NA",
                "pl:EARTH",
                "pl:US",
                "pl:US:FL",
                "pl:US:FL:Okaloosa",
                CRESTVIEW,
            ]
        );
        for ancestor in [
            "pl:US:FL:Okaloosa",
            "pl:US:FL",
            "pl:US",
            "pl:CONT:NA",
            "pl:EARTH",
        ] {
            let (light, count) = store.light(&tree, ancestor).expect("ancestor light");
            assert_eq!(light, PlaceLight::OnLitPath, "{ancestor}");
            assert_eq!(light.word(count), "on a lit path");
            assert_eq!(count, 0);
        }
        // The far place stays dark.
        let (light, _) = store.light(&tree, ROBESONIA).expect("far light");
        assert_eq!(light, PlaceLight::Dark);
        // The leaf and the belonging tests.
        let declared = store.declared_for("ada").expect("declared").expect("some");
        assert_eq!(declared.leaf("ada"), format!("{CRESTVIEW}/@ada"));
        assert!(store.belongs(&tree, "ada", "pl:US:FL").expect("belongs"));
        assert!(!store.belongs(&tree, "ada", "pl:US:PA").expect("belongs"));
        assert!(!store.belongs(&tree, "bob", CRESTVIEW).expect("belongs"));
    }

    #[test]
    fn the_last_member_leaving_leaves_the_place_dormant_never_deleted() {
        let tree = fixture_tree();
        let (_dir, store) = fixture_store();
        store
            .declare(&tree, "ada", CRESTVIEW, &[], &[], 100)
            .expect("declare home");
        store
            .set_board_topic(CRESTVIEW, "topic-1")
            .expect("board topic");
        // Ada moves away: Crestview empties.
        let outcome = store
            .declare(&tree, "ada", ROBESONIA, &[], &[], 200)
            .expect("declare elsewhere");
        assert_eq!(outcome.went_dormant, vec![CRESTVIEW.to_string()]);
        let record = store
            .activation(CRESTVIEW)
            .expect("activation")
            .expect("the record stands");
        assert!(record.dormant);
        assert_eq!(record.woken_at, Some(100));
        assert_eq!(record.board_topic_id.as_deref(), Some("topic-1"));
        let (light, _) = store.light(&tree, CRESTVIEW).expect("light");
        assert_eq!(light, PlaceLight::Dormant);
        assert_eq!(light.state(), "dormant");
        // And it wakes again with its history intact.
        let outcome = store
            .declare(&tree, "bob", CRESTVIEW, &[], &[], 300)
            .expect("declare back");
        assert_eq!(outcome.newly_woken, vec![CRESTVIEW.to_string()]);
        let record = store.activation(CRESTVIEW).expect("a").expect("record");
        assert!(!record.dormant);
        assert_eq!(record.woken_at, Some(100));
        assert_eq!(record.board_topic_id.as_deref(), Some("topic-1"));
    }

    #[test]
    fn declare_validates_against_the_pack_and_writes_nothing_on_refusal() {
        let tree = fixture_tree();
        let (_dir, store) = fixture_store();
        let err = store
            .declare(&tree, "ada", "pl:US:XX:Nowhere:1", &[], &[], 100)
            .expect_err("unknown place refuses");
        assert!(err.contains("not on the tree"), "{err}");
        let err = store
            .declare(&tree, "ada", "pl:US:FL:Okaloosa:999999999", &[], &[], 100)
            .expect_err("retired stub refuses");
        assert!(err.contains("retired"), "{err}");
        let err = store
            .declare(
                &tree,
                "ada",
                CRESTVIEW,
                &["pl:US:PA".to_string(), ROBESONIA.to_string()],
                &["pl:US:FL".to_string()],
                100,
            )
            .expect_err("four places refuse");
        assert!(err.contains("at most"), "{err}");
        assert!(store.declared_for("ada").expect("read").is_none());
        assert!(store.activation(CRESTVIEW).expect("read").is_none());
    }

    #[test]
    fn roots_and_road_wake_too_and_the_count_reads_belonging() {
        let tree = fixture_tree();
        let (_dir, store) = fixture_store();
        // Any declaration wakes (§5.2): a roots declaration is a
        // place's first light even with no home declaration.
        let outcome = store
            .declare(&tree, "ada", ROBESONIA, &[CRESTVIEW.to_string()], &[], 100)
            .expect("declare");
        assert_eq!(outcome.newly_woken.len(), 2);
        let (light, count) = store.light(&tree, CRESTVIEW).expect("light");
        assert_eq!(light, PlaceLight::Lit);
        assert_eq!(count, 1);
        let declared = store.declared_for("ada").expect("d").expect("some");
        assert_eq!(declared.home, ROBESONIA);
        assert_eq!(declared.roots, vec![CRESTVIEW.to_string()]);
        // A second member makes a hearth of two.
        store
            .declare(&tree, "bob", CRESTVIEW, &[], &[], 110)
            .expect("declare");
        let (light, count) = store.light(&tree, CRESTVIEW).expect("light");
        assert_eq!(count, 2);
        assert_eq!(light.word(count), "hearth");
    }

    // ------------------------------------------------------------
    // Slice 2: petitions, planting, the overlay, raised hands
    // ------------------------------------------------------------

    fn fixture_petitions() -> (tempfile::TempDir, PlacePetitionsStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = PlacePetitionsStore::load_from_path(dir.path().join(PETITIONS_FILE))
            .expect("petitions store");
        (dir, store)
    }

    const OKALOOSA: &str = "pl:US:FL:Okaloosa";
    const RETIRED: &str = "pl:US:FL:Okaloosa:999999999";

    #[test]
    fn the_slug_folds_names_to_the_planted_id_shape() {
        assert_eq!(place_slug("Wrights"), "wrights");
        assert_eq!(place_slug("Fort  Walton Beach"), "fort-walton-beach");
        assert_eq!(place_slug("  --St. Marys-- "), "st-marys");
        assert_eq!(place_slug("Café René"), "caf-ren");
        assert_eq!(place_slug("!!!"), "");
        assert_eq!(place_slug(""), "");
    }

    #[test]
    fn propose_refuses_each_way_in_its_own_sentence() {
        let tree = fixture_tree();
        let (_dir, petitions) = fixture_petitions();
        let err = petitions
            .propose(&tree, "ada", "   ", CRESTVIEW, 100)
            .expect_err("no name refuses");
        assert_eq!(
            err,
            "The petition names no place. A petition carries the name of the place that is missing."
        );
        let long = "a".repeat(81);
        let err = petitions
            .propose(&tree, "ada", &long, CRESTVIEW, 100)
            .expect_err("long name refuses");
        assert_eq!(
            err,
            "That name is too long for a place. Eighty letters at most."
        );
        let err = petitions
            .propose(&tree, "ada", "Wrights", "pl:US:XX", 100)
            .expect_err("unknown parent refuses");
        assert_eq!(
            err,
            "That parent place is not on the tree: pl:US:XX. A new place hangs from a place the tree holds."
        );
        let err = petitions
            .propose(&tree, "ada", "Wrights", RETIRED, 100)
            .expect_err("retired parent refuses");
        assert_eq!(
            err,
            format!(
                "That place has retired from the tree: {RETIRED}. Nothing new hangs from a retired place."
            )
        );
        // Crestview already stands under Okaloosa County.
        let err = petitions
            .propose(&tree, "ada", "  crestview ", OKALOOSA, 100)
            .expect_err("standing sibling refuses");
        assert_eq!(
            err,
            "That place already stands under Okaloosa County. It is not missing."
        );
        // Nothing was written by any refusal.
        assert!(petitions.petitions().expect("read").is_empty());
    }

    #[test]
    fn an_open_petition_refuses_its_own_duplicate() {
        let tree = fixture_tree();
        let (_dir, petitions) = fixture_petitions();
        let first = petitions
            .propose(&tree, "ada", "Wrights", CRESTVIEW, 100)
            .expect("propose");
        assert_eq!(first.id, 1);
        assert_eq!(first.status, "open");
        let err = petitions
            .propose(&tree, "bob", "  WRIGHTS ", CRESTVIEW, 110)
            .expect_err("duplicate open refuses");
        assert_eq!(
            err,
            "That place is already asked for under Crestview. Its petition stands open before the Table."
        );
        // The same name under a different parent is a different ask.
        let other = petitions
            .propose(&tree, "bob", "Wrights", ROBESONIA, 110)
            .expect("propose elsewhere");
        assert_eq!(other.id, 2);
    }

    #[test]
    fn placing_a_petition_plants_the_place_and_a_declare_lights_it() {
        let mut tree = fixture_tree();
        let (_dir, petitions) = fixture_petitions();
        let (_dir2, store) = fixture_store();
        let petition = petitions
            .propose(&tree, "ada", "Wrights", CRESTVIEW, 100)
            .expect("propose");
        let decided = petitions
            .decide(
                &mut tree,
                petition.id,
                "cara",
                "place",
                Some("  The map missed it. "),
                200,
            )
            .expect("decide place");
        assert_eq!(decided.status, "placed");
        assert_eq!(decided.decided_by.as_deref(), Some("cara"));
        assert_eq!(decided.decided_at, Some(200));
        assert_eq!(
            decided.decision_words.as_deref(),
            Some("The map missed it.")
        );
        let place_id = format!("{CRESTVIEW}:local:wrights");
        assert_eq!(decided.place_id.as_deref(), Some(place_id.as_str()));
        assert_eq!(decided.place_level, Some(6));
        // The node stands in the tree, under its parent, and
        // its ancestors resolve through the pack.
        let node = tree.get(&place_id).expect("planted node stands");
        assert_eq!(node.name, "Wrights");
        assert_eq!(node.level, 6);
        assert!(!node.retired);
        let children: Vec<&str> = tree
            .children_of(CRESTVIEW)
            .iter()
            .map(|child| child.name.as_str())
            .collect();
        assert_eq!(children, vec!["Wrights"]);
        let ancestors: Vec<&str> = tree
            .ancestors_of(&place_id)
            .iter()
            .map(|ancestor| ancestor.name.as_str())
            .collect();
        assert_eq!(ancestors.last().copied(), Some("Crestview"));
        // A declare of the planted id works and lights it.
        let outcome = store
            .declare(&tree, "ada", &place_id, &[], &[], 300)
            .expect("declare the planted place");
        assert_eq!(outcome.newly_woken, vec![place_id.clone()]);
        let (light, count) = store.light(&tree, &place_id).expect("light");
        assert_eq!(light, PlaceLight::Lit);
        assert_eq!(count, 1);
    }

    #[test]
    fn slug_collisions_take_suffixes_and_an_empty_slug_takes_the_petition_number() {
        let mut tree = fixture_tree();
        let (_dir, petitions) = fixture_petitions();
        // "Wrights!" and "Wrights?" are different names that
        // fold to the same slug.
        let first = petitions
            .propose(&tree, "ada", "Wrights!", CRESTVIEW, 100)
            .expect("propose");
        let second = petitions
            .propose(&tree, "ada", "Wrights?", CRESTVIEW, 100)
            .expect("propose");
        let first = petitions
            .decide(&mut tree, first.id, "cara", "place", None, 200)
            .expect("place first");
        assert_eq!(
            first.place_id.as_deref(),
            Some(format!("{CRESTVIEW}:local:wrights").as_str())
        );
        let second = petitions
            .decide(&mut tree, second.id, "cara", "place", None, 200)
            .expect("place second");
        assert_eq!(
            second.place_id.as_deref(),
            Some(format!("{CRESTVIEW}:local:wrights-2").as_str())
        );
        // A name of pure punctuation folds to no slug at all.
        let punct = petitions
            .propose(&tree, "ada", "!!!", CRESTVIEW, 100)
            .expect("propose");
        let punct = petitions
            .decide(&mut tree, punct.id, "cara", "place", None, 200)
            .expect("place punctuation");
        assert_eq!(
            punct.place_id.as_deref(),
            Some(format!("{CRESTVIEW}:local:place-{}", punct.id).as_str())
        );
        assert_eq!(punct.decision_words, None);
    }

    #[test]
    fn declining_stamps_the_decision_and_plants_nothing() {
        let mut tree = fixture_tree();
        let (_dir, petitions) = fixture_petitions();
        let petition = petitions
            .propose(&tree, "ada", "Nowhereville", CRESTVIEW, 100)
            .expect("propose");
        let before = tree.len();
        let decided = petitions
            .decide(
                &mut tree,
                petition.id,
                "cara",
                "decline",
                Some("  Not a place. "),
                200,
            )
            .expect("decide decline");
        assert_eq!(decided.status, "declined");
        assert_eq!(decided.decided_by.as_deref(), Some("cara"));
        assert_eq!(decided.decided_at, Some(200));
        assert_eq!(decided.decision_words.as_deref(), Some("Not a place."));
        assert_eq!(decided.place_id, None);
        assert_eq!(tree.len(), before);
        assert!(petitions.planted_nodes().expect("planted").is_empty());
        // A decided petition cannot be decided again, and an
        // unknown number and a third way refuse in their words.
        let err = petitions
            .decide(&mut tree, petition.id, "cara", "place", None, 300)
            .expect_err("second decision refuses");
        assert_eq!(err, "That petition has already been decided.");
        let err = petitions
            .decide(&mut tree, 999, "cara", "place", None, 300)
            .expect_err("unknown number refuses");
        assert_eq!(err, "No petition by that number stands.");
        let open = petitions
            .propose(&tree, "ada", "Elsewhere", CRESTVIEW, 100)
            .expect("propose");
        let err = petitions
            .decide(&mut tree, open.id, "cara", "maybe", None, 300)
            .expect_err("a third way refuses");
        assert_eq!(
            err,
            "A petition is decided one of two ways: place it, or decline it."
        );
    }

    #[test]
    fn the_boot_derivation_and_the_overlay_artifact_agree_with_the_store() {
        let mut tree = fixture_tree();
        let (dir, petitions) = fixture_petitions();
        let petition = petitions
            .propose(&tree, "ada", "Wrights", CRESTVIEW, 100)
            .expect("propose");
        petitions
            .decide(&mut tree, petition.id, "cara", "place", None, 200)
            .expect("place it");
        // Re-applying the derivation to a fresh tree reproduces
        // the planted child exactly.
        let nodes = petitions.planted_nodes().expect("planted nodes");
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].by, "ada");
        assert_eq!(nodes[0].decided_at, 200);
        let mut fresh = fixture_tree();
        for node in &nodes {
            assert!(fresh.insert_planted(&node.place_id, &node.parent_id, &node.name, node.level));
        }
        let children: Vec<&str> = fresh
            .children_of(CRESTVIEW)
            .iter()
            .map(|child| child.id.as_str())
            .collect();
        assert_eq!(
            children,
            vec![format!("{CRESTVIEW}:local:wrights").as_str()]
        );
        // The overlay artifact parses and matches: header, then
        // the one planted line in the pack's compact keys.
        petitions
            .write_overlay_artifact(dir.path(), "world-fixture")
            .expect("write overlay");
        let text = std::fs::read_to_string(dir.path().join(OVERLAY_FILE)).expect("read overlay");
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("overlay line parses"))
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["format"], "macksie-world-overlay");
        assert_eq!(lines[0]["format_version"], 1);
        assert_eq!(lines[0]["base_pack_version"], "world-fixture");
        assert_eq!(lines[0]["amendments"], 1);
        assert_eq!(lines[1]["i"], format!("{CRESTVIEW}:local:wrights"));
        assert_eq!(lines[1]["p"], CRESTVIEW);
        assert_eq!(lines[1]["l"], 6);
        assert_eq!(lines[1]["n"], "Wrights");
        assert_eq!(lines[1]["planted"], true);
        assert_eq!(lines[1]["by"], "ada");
        assert_eq!(lines[1]["at"], 200);
        assert_eq!(lines[1]["petition"], petition.id);
    }

    #[test]
    fn insert_planted_refuses_a_standing_id_and_a_missing_parent() {
        let mut tree = fixture_tree();
        assert!(!tree.insert_planted(CRESTVIEW, OKALOOSA, "Crestview Again", 5));
        assert!(!tree.insert_planted("pl:NEW", "pl:MISSING", "New", 1));
        assert_eq!(tree.len(), 10);
    }

    #[test]
    fn the_hands_normalization_folds_case_and_whitespace() {
        assert_eq!(
            normalize_place_name("  Fort   Walton\tBeach "),
            "fort walton beach"
        );
        assert_eq!(normalize_place_name("CRESTVIEW"), "crestview");
        assert_eq!(normalize_place_name(""), "");
    }

    /// A stub entrance on loopback, in the bank stub's habit:
    /// it serves the one Scroll hands reading.
    async fn start_hands_stub(body: serde_json::Value) -> String {
        use axum::{Json, Router, routing::get};
        let app = Router::new().route(
            "/api/v1/scroll/hands",
            get(move || {
                let body = body.clone();
                async move { Json(body) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind stub");
        let port = listener.local_addr().expect("stub address").port();
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve stub");
        });
        format!("http://127.0.0.1:{port}")
    }

    async fn dead_base() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind for a dead port");
        let port = listener.local_addr().expect("address").port();
        drop(listener);
        format!("http://127.0.0.1:{port}")
    }

    #[tokio::test]
    async fn scroll_hands_refresh_sum_duplicates_and_survive_a_sick_entrance() {
        let hands = ScrollHands::new();
        // No base configured answers honestly zero.
        assert_eq!(hands.count_for(None, "Crestview", 1_000).await, 0);
        let base = start_hands_stub(serde_json::json!({
            "hands": [
                { "place": "Crestview", "count": 3 },
                { "place": " crestview  ", "count": 2 },
                { "place": "Wrights", "count": 4 },
            ]
        }))
        .await;
        // Duplicates sum under the normalized name; the reading
        // is by normalized name too.
        assert_eq!(hands.count_for(Some(&base), "CRESTVIEW", 1_000).await, 5);
        assert_eq!(hands.count_for(Some(&base), "wrights", 1_000).await, 4);
        assert_eq!(hands.count_for(Some(&base), "Nowhere", 1_000).await, 0);
        // Inside the window the cache answers without a fetch.
        let dead = dead_base().await;
        assert_eq!(hands.count_for(Some(&dead), "Crestview", 1_100).await, 5);
        // Past the window a failed refresh keeps the old counts.
        assert_eq!(hands.count_for(Some(&dead), "Crestview", 2_000).await, 5);
    }

    /// A stub entrance for the waiting road: it answers with the
    /// given status and body, counts the fetches it served, and
    /// remembers the Authorization header of the latest one.
    async fn start_waiting_stub(
        status: u16,
        body: serde_json::Value,
    ) -> (
        String,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
        std::sync::Arc<Mutex<Option<String>>>,
    ) {
        use axum::{Json, Router, http::HeaderMap, routing::get};
        let fetches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = std::sync::Arc::new(Mutex::new(None));
        let (fetches_in, seen_in) = (fetches.clone(), seen.clone());
        let app = Router::new().route(
            "/api/v1/scroll/waiting",
            get(move |headers: HeaderMap| {
                let body = body.clone();
                let (fetches, seen) = (fetches_in.clone(), seen_in.clone());
                async move {
                    fetches.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    *seen.lock().unwrap() = headers
                        .get("authorization")
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_string);
                    (
                        axum::http::StatusCode::from_u16(status).expect("status"),
                        Json(body),
                    )
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind waiting stub");
        let port = listener.local_addr().expect("stub address").port();
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve stub");
        });
        (format!("http://127.0.0.1:{port}"), fetches, seen)
    }

    fn waiting_body() -> serde_json::Value {
        serde_json::json!({
            "ok": true,
            "waiting": [
                { "name": "Ada", "place": "Crestview", "createdAt": "2026-12-08T10:00:00Z" },
                { "name": "Ben", "place": "", "createdAt": "2026-12-07T09:30:00Z" },
            ]
        })
    }

    #[tokio::test]
    async fn scroll_waiting_reads_rows_caches_and_survives_a_sick_entrance() {
        let waiting = ScrollWaiting::new();
        // No base configured answers an empty list.
        assert!(waiting.waiting(None, Some("key"), 1_000).await.is_empty());
        let (base, fetches, _seen) = start_waiting_stub(200, waiting_body()).await;
        let rows = waiting.waiting(Some(&base), Some("key"), 1_000).await;
        assert_eq!(
            rows,
            vec![
                ScrollWaitingRow {
                    name: "Ada".into(),
                    place: "Crestview".into(),
                    created_at: "2026-12-08T10:00:00Z".into(),
                },
                ScrollWaitingRow {
                    name: "Ben".into(),
                    place: String::new(),
                    created_at: "2026-12-07T09:30:00Z".into(),
                },
            ]
        );
        // Inside the window the cache answers without a refetch,
        // even from a dead base.
        let dead = dead_base().await;
        assert_eq!(waiting.waiting(Some(&base), Some("key"), 1_100).await, rows);
        assert_eq!(waiting.waiting(Some(&dead), Some("key"), 1_200).await, rows);
        assert_eq!(fetches.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Past the window a failed refresh keeps the last good rows.
        assert_eq!(waiting.waiting(Some(&dead), Some("key"), 2_000).await, rows);
        // So does a refusal (403) — and it does not stamp the
        // fetch time, so the next reading tries again.
        let (refusing, refusals, _) =
            start_waiting_stub(403, serde_json::json!({ "ok": false })).await;
        assert_eq!(waiting.waiting(Some(&refusing), None, 2_100).await, rows);
        assert_eq!(waiting.waiting(Some(&refusing), None, 2_200).await, rows);
        assert_eq!(refusals.load(std::sync::atomic::Ordering::SeqCst), 2);
        // A 200 with no `waiting` array is a sick answer too.
        let (odd, _, _) = start_waiting_stub(200, serde_json::json!({ "ok": true })).await;
        assert_eq!(waiting.waiting(Some(&odd), None, 2_300).await, rows);
    }

    #[tokio::test]
    async fn scroll_waiting_sends_the_bearer_only_when_a_key_is_configured() {
        let (base, _, seen) = start_waiting_stub(200, waiting_body()).await;
        let with_key = ScrollWaiting::new();
        with_key
            .waiting(Some(&base), Some("bridge-secret"), 1_000)
            .await;
        assert_eq!(
            seen.lock().unwrap().as_deref(),
            Some("Bearer bridge-secret")
        );
        let without_key = ScrollWaiting::new();
        without_key.waiting(Some(&base), None, 1_000).await;
        assert_eq!(seen.lock().unwrap().as_deref(), None);
    }
}
