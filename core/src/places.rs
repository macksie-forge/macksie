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
                    format!("World Pack place {} names a parent that is not in the pack", line.i)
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
    pub fn light(
        &self,
        tree: &WorldTree,
        place_id: &str,
    ) -> AppResult<(PlaceLight, usize)> {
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
        assert!(tree.get("pl:US:FL:Okaloosa:999999999").expect("stub").retired);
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
        store.set_board_topic(CRESTVIEW, "topic-1").expect("board topic");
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
}
