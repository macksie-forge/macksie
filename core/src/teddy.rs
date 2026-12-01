//! TEDDY QUEST — the Catalog of Everything (TEDDY-QUEST.md
//! §8, slices 1–2): the catalog game. A member photographs a
//! real thing, gives it a name and a story, and it stands on
//! their shelf. Slice 1 is PRIVATE/FAMILY ONLY: a specimen is
//! visible to its owner and to the owner's family circle, and
//! to no one else. There is no public road of any kind and no
//! Table gate (slice 3).
//!
//! Slice 2 grows the kind-tree (§3): every thing takes its
//! place on a shelf of kinds. The seed tree ships small and
//! real — the three great limbs (made, grown, found) and the
//! families the first players reach for. A member whose thing
//! fits no standing kind proposes one and catalogs under it
//! at once, marked unconfirmed; a keeper of kinds confirms,
//! renames, re-places, or merges kinds, and every move of a
//! specimen's shelf stands on the specimen's own record.
//!
//! The photo itself is the Library's: the app uploads it
//! through the library upload road (EXIF stripped at the door
//! there) and catalogs the landed photo here by its pictures-
//! shelf path. This store keeps only the record — dropping a
//! specimen never touches the photo.
//!
//! The record adopts the stuffies README shape: a name and a
//! story, where the story carries the thing's personality and
//! backstory. A specimen may also carry a portrait ask
//! (`portrait_state` "none" | "queued") — slice 1 only queues
//! the ask and remembers when it was made; the portrait work
//! itself is named here, not built.
//!
//! Storage follows the wall/planner idiom: the shelf rests in
//! `teddy.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper), held behind a Mutex.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    places::place_slug,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const TEDDY_FILE: &str = "teddy.json";

/// The one no-oracle sentence: an unknown id and another
/// member's id answer exactly the same words, so the roads
/// never say whether a thing stands in someone else's
/// collection.
pub const NO_SUCH_SPECIMEN: &str = "No such thing stands in your collection.";

/// The shelf sentence: an unknown kind and a merged-away kind
/// answer exactly the same words.
pub const NO_SUCH_KIND: &str = "That shelf does not stand in the catalog.";

pub const NAME_MAX_CHARS: usize = 120;
pub const STORY_MAX_CHARS: usize = 2000;
pub const KIND_NAME_MAX_CHARS: usize = 80;
pub const KIND_LINE_MAX_CHARS: usize = 200;

/// One photograph of a specimen beyond the first: the path on
/// the pictures shelf and the moment it was added — a thing
/// may be photographed again as it ages, and the card keeps
/// its years.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SpecimenPhoto {
    pub path: String,
    pub added_at: u64,
}

/// One move of a specimen from shelf to shelf, standing on
/// the specimen's own record forever: where it stood, where
/// it stands, whose hand moved it, and when.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlacementMove {
    pub from_kind_id: Option<String>,
    pub to_kind_id: String,
    pub by: String,
    pub at: u64,
}

/// One cataloged thing standing on a member's shelf.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Specimen {
    pub id: String,
    pub owner: String,
    /// The photo's path on the Library's pictures shelf.
    pub photo_path: String,
    pub name: String,
    /// The thing's story: its personality and backstory.
    pub story: String,
    pub cataloged_at: u64,
    /// "none" | "queued" — the portrait ask, as it stands.
    pub portrait_state: String,
    #[serde(default)]
    pub portrait_queued_at: Option<u64>,
    /// The kind this specimen stands under, if it has been
    /// placed. Slice-1 records carry none.
    #[serde(default)]
    pub kind_id: Option<String>,
    /// Photographs beyond the first, in the order they were
    /// added.
    #[serde(default)]
    pub extra_photos: Vec<SpecimenPhoto>,
    /// Every move of this specimen from shelf to shelf.
    #[serde(default)]
    pub placement: Vec<PlacementMove>,
    /// The names of specimens merged into this one, in the
    /// order they were folded in.
    #[serde(default)]
    pub merged_names: Vec<String>,
}

/// One kind: what a thing *is* — a brown bear stuffy, a claw
/// hammer, a monstera. Kinds are never deleted; a merged kind
/// stands retired with the shelf it was folded into.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    /// One plain line on what makes this kind itself.
    pub line: String,
    /// "confirmed" | "proposed" | "merged".
    pub status: String,
    #[serde(default)]
    pub merged_into: Option<String>,
    #[serde(default)]
    pub proposed_by: Option<String>,
    /// The first member to catalog a thing under this kind.
    #[serde(default)]
    pub first_cataloger: Option<String>,
    pub created_at: u64,
    #[serde(default)]
    pub confirmed_by: Option<String>,
    #[serde(default)]
    pub confirmed_at: Option<u64>,
}

#[derive(Default, Deserialize, Serialize)]
struct TeddyData {
    #[serde(default)]
    specimens: Vec<Specimen>,
    #[serde(default)]
    kinds: Vec<Kind>,
    /// The granted kind-keepers, by normalized name. Founding
    /// members keep kinds by birth; this list is who the
    /// founders have opened the keeping to.
    #[serde(default)]
    keepers: Vec<String>,
}

/// How a cataloged thing takes its place: under a standing
/// kind, under a kind proposed in the same breath, or not
/// placed at all (the slice-1 shape).
pub enum CatalogPlacement {
    None,
    Under(String),
    Propose {
        name: String,
        parent_id: Option<String>,
        line: String,
    },
}

/// The seed tree (§3.1): the three great limbs and the
/// families the first players reach for — (name, parent name).
/// Parents always stand before their children in this list.
const SEED_TREE: &[(&str, Option<&str>, &str)] = &[
    ("Made Things", None, "Everything a person's hands have made."),
    ("Stuffed Animals", Some("Made Things"), "Soft friends, sewn and stuffed."),
    ("Bears", Some("Stuffed Animals"), "Every kind of stuffed bear."),
    ("Bunnies", Some("Stuffed Animals"), "Stuffed bunnies and rabbits."),
    ("Cats", Some("Stuffed Animals"), "Stuffed cats of every stripe."),
    ("Dogs", Some("Stuffed Animals"), "Stuffed dogs, loyal as the real ones."),
    ("Dolls", Some("Stuffed Animals"), "Dolls of cloth and care."),
    ("Brown Bear Stuffy", Some("Bears"), "A stuffed bear in brown."),
    ("Polar Bear Stuffy", Some("Bears"), "A stuffed bear in white, from the far north."),
    ("Bunny Stuffy", Some("Bunnies"), "One stuffed bunny, ears and all."),
    ("Cat Stuffy", Some("Cats"), "One stuffed cat, whiskers and all."),
    ("Dog Stuffy", Some("Dogs"), "One stuffed dog, ready to be loved."),
    ("Rag Doll", Some("Dolls"), "A doll of rags and stitches."),
    ("Toys", Some("Made Things"), "Things made for playing."),
    ("Wooden Train", Some("Toys"), "A train of wood that runs on imagination."),
    ("Building Blocks", Some("Toys"), "Blocks for building whatever comes to mind."),
    ("Tools", Some("Made Things"), "Things made for making and mending."),
    ("Claw Hammer", Some("Tools"), "A hammer with a claw for pulling nails."),
    ("Hand Plane", Some("Tools"), "A plane for smoothing wood by hand."),
    ("Instruments", Some("Made Things"), "Things made for music."),
    ("Acoustic Guitar", Some("Instruments"), "A guitar that sings without a plug."),
    ("Kitchen Things", Some("Made Things"), "The tools of the kitchen."),
    ("Teapot", Some("Kitchen Things"), "A pot for brewing tea."),
    ("Cast-Iron Pan", Some("Kitchen Things"), "A heavy pan that outlives its cook."),
    ("Grown Things", None, "Everything that grows on its own."),
    ("Plants", Some("Grown Things"), "Green things that grow in pots and gardens."),
    ("Monstera", Some("Plants"), "A plant with great split leaves."),
    ("Fern", Some("Plants"), "A plant of soft green fronds."),
    ("Found Things", None, "Everything the world left lying to be found."),
    ("Rocks and Shells", Some("Found Things"), "What the ground and the shore give up."),
    ("Smooth Stone", Some("Rocks and Shells"), "A stone worn smooth by water and time."),
    ("Spiral Shell", Some("Rocks and Shells"), "A shell that curls in a spiral."),
];

fn seed_kinds() -> Vec<Kind> {
    let mut kinds: Vec<Kind> = Vec::new();
    for (name, parent_name, line) in SEED_TREE {
        let parent_id = parent_name.map(|parent| {
            kinds
                .iter()
                .find(|kind: &&Kind| kind.name == *parent)
                .expect("seed parents stand before their children")
                .id
                .clone()
        });
        kinds.push(Kind {
            id: format!("kind:{}", place_slug(name)),
            name: name.to_string(),
            parent_id,
            line: line.to_string(),
            status: "confirmed".to_string(),
            merged_into: None,
            proposed_by: None,
            first_cataloger: None,
            created_at: 0,
            confirmed_by: None,
            confirmed_at: None,
        });
    }
    kinds
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

/// A specimen as the Teddy roads show it: the record's own
/// words, the portrait ask nested as its own small shape, and
/// — slice 2 — its photographs with their years, the kind it
/// stands under, every move of its shelf, and the names of
/// the things folded into it. Kind names resolve from the
/// store; kinds are never deleted, so they always resolve.
fn specimen_json_in(data: &TeddyData, specimen: &Specimen) -> Value {
    let kind_name = |kind_id: &str| -> Value {
        data.kinds
            .iter()
            .find(|kind| kind.id == kind_id)
            .map(|kind| Value::String(kind.name.clone()))
            .unwrap_or(Value::Null)
    };
    let mut photos = vec![json!({
        "path": specimen.photo_path,
        "added_at": specimen.cataloged_at,
    })];
    for photo in &specimen.extra_photos {
        photos.push(json!({ "path": photo.path, "added_at": photo.added_at }));
    }
    let kind = specimen.kind_id.as_ref().and_then(|kind_id| {
        data.kinds.iter().find(|kind| &kind.id == kind_id).map(|kind| {
            json!({
                "id": kind.id,
                "name": kind.name,
                "status": kind.status,
            })
        })
    });
    let placement: Vec<Value> = specimen
        .placement
        .iter()
        .map(|moved| {
            json!({
                "from_kind_id": moved.from_kind_id,
                "from_name": moved.from_kind_id.as_ref().map(|id| kind_name(id)),
                "to_kind_id": moved.to_kind_id,
                "to_name": kind_name(&moved.to_kind_id),
                "by": moved.by,
                "at": moved.at,
            })
        })
        .collect();
    json!({
        "id": specimen.id,
        "owner": specimen.owner,
        "name": specimen.name,
        "story": specimen.story,
        "photo_path": specimen.photo_path,
        "cataloged_at": specimen.cataloged_at,
        "portrait": {
            "state": specimen.portrait_state,
            "queued_at": specimen.portrait_queued_at,
        },
        "photos": photos,
        "kind_id": specimen.kind_id,
        "kind": kind,
        "placement": placement,
        "merged_names": specimen.merged_names,
    })
}

/// A kind as the Teddy roads show it, with the count of
/// specimens standing under it for the reader at hand.
pub fn kind_json(kind: &Kind, specimen_count: usize) -> Value {
    json!({
        "id": kind.id,
        "name": kind.name,
        "parent_id": kind.parent_id,
        "line": kind.line,
        "status": kind.status,
        "merged_into": kind.merged_into,
        "proposed_by": kind.proposed_by,
        "first_cataloger": kind.first_cataloger,
        "created_at": kind.created_at,
        "confirmed_by": kind.confirmed_by,
        "confirmed_at": kind.confirmed_at,
        "specimen_count": specimen_count,
    })
}

/// The name law, shared by catalog and edit: a thing needs its
/// name first, and a name is a few words. Answers the trimmed
/// name as it will stand.
fn valid_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("A thing needs its name first.".to_string());
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err("That name is too long. A name is a few words.".to_string());
    }
    Ok(name)
}

/// The story law, shared by catalog and edit: the story may
/// be long, but it tells the heart of it.
fn valid_story(story: &str) -> AppResult<String> {
    if story.chars().count() > STORY_MAX_CHARS {
        return Err("That story is too long. Tell the heart of it.".to_string());
    }
    Ok(story.to_string())
}

/// The kind name law: a kind needs its name first, and a
/// kind's name is a few words. Answers the trimmed name.
fn valid_kind_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("A kind needs its name first.".to_string());
    }
    if name.chars().count() > KIND_NAME_MAX_CHARS {
        return Err("That name is too long. A kind's name is a few words.".to_string());
    }
    Ok(name)
}

/// The kind line law: one line is enough.
fn valid_kind_line(line: &str) -> AppResult<String> {
    let line = line.trim().to_string();
    if line.chars().count() > KIND_LINE_MAX_CHARS {
        return Err("That line is too long. One line is enough.".to_string());
    }
    Ok(line)
}

impl TeddyData {
    /// A kind stands in the catalog when it is on the tree and
    /// has not been merged away.
    fn kind_stands(&self, kind_id: &str) -> bool {
        self.kinds
            .iter()
            .any(|kind| kind.id == kind_id && kind.status != "merged")
    }

    fn kind_index(&self, kind_id: &str) -> Option<usize> {
        self.kinds.iter().position(|kind| kind.id == kind_id)
    }

    /// The sibling law: no two standing kinds under one parent
    /// carry the same name. `exclude` spares the kind being
    /// renamed or re-placed from refusing itself.
    fn sibling_stands(
        &self,
        parent_id: Option<&str>,
        name: &str,
        exclude: Option<&str>,
    ) -> bool {
        let wanted = normalize(name);
        self.kinds.iter().any(|kind| {
            kind.status != "merged"
                && kind.parent_id.as_deref() == parent_id
                && Some(kind.id.as_str()) != exclude
                && normalize(&kind.name) == wanted
        })
    }

    /// The id a new kind takes: "kind:{slug}", the slug folded
    /// from its name like the places slug; collisions take
    /// -2, -3 suffixes. An id never changes after creation.
    fn fresh_kind_id(&self, name: &str) -> String {
        let base = format!("kind:{}", place_slug(name));
        if self.kind_index(&base).is_none() {
            return base;
        }
        let mut suffix = 2;
        loop {
            let candidate = format!("{base}-{suffix}");
            if self.kind_index(&candidate).is_none() {
                return candidate;
            }
            suffix += 1;
        }
    }

    /// Whether `candidate` is `ancestor` itself or stands
    /// anywhere beneath it on the tree.
    fn is_self_or_descendant(&self, ancestor: &str, candidate: &str) -> bool {
        let mut candidate = candidate.to_string();
        loop {
            if candidate == ancestor {
                return true;
            }
            match self
                .kinds
                .iter()
                .find(|kind| kind.id == candidate)
                .and_then(|kind| kind.parent_id.clone())
            {
                Some(parent) => candidate = parent,
                None => return false,
            }
        }
    }

    /// The shared discipline of a new kind (proposed at the
    /// catalog desk or standing alone): the name law, the line
    /// law, a parent shelf that stands, and the sibling law.
    /// Answers the trimmed name, the standing parent's id, and
    /// the trimmed line.
    fn validate_new_kind(
        &self,
        name: &str,
        parent_id: Option<&str>,
        line: &str,
    ) -> AppResult<(String, String, String)> {
        let name = valid_kind_name(name)?;
        let line = valid_kind_line(line)?;
        let parent_id = match parent_id {
            None => {
                return Err(
                    "A new kind needs a shelf to stand on. Pick the shelf it belongs to."
                        .to_string(),
                );
            }
            Some(parent_id) => parent_id,
        };
        if !self.kind_stands(parent_id) {
            return Err(NO_SUCH_KIND.to_string());
        }
        if self.sibling_stands(Some(parent_id), &name, None) {
            return Err("A shelf by that name already stands here.".to_string());
        }
        Ok((name, parent_id.to_string(), line))
    }

    /// Stand a new proposed kind on the tree. The caller has
    /// already run `validate_new_kind` on these words.
    fn stand_proposed_kind(
        &mut self,
        proposer: &str,
        name: String,
        parent_id: String,
        line: String,
        now: u64,
    ) -> Kind {
        let kind = Kind {
            id: self.fresh_kind_id(&name),
            name,
            parent_id: Some(parent_id),
            line,
            status: "proposed".to_string(),
            merged_into: None,
            proposed_by: Some(proposer.to_string()),
            first_cataloger: Some(proposer.to_string()),
            created_at: now,
            confirmed_by: None,
            confirmed_at: None,
        };
        self.kinds.push(kind.clone());
        kind
    }

    /// Every photograph a specimen carries, primary first.
    fn photo_paths(specimen: &Specimen) -> Vec<String> {
        let mut paths = vec![specimen.photo_path.clone()];
        paths.extend(specimen.extra_photos.iter().map(|photo| photo.path.clone()));
        paths
    }
}

/// File-backed store for Teddy Quest: one snapshot file, the
/// wall/planner discipline.
pub struct TeddyStore {
    path: PathBuf,
    inner: Mutex<TeddyData>,
}

pub fn load_teddy_store(base_dir: Option<&Path>) -> AppResult<TeddyStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    TeddyStore::load_from_path(dir.join(TEDDY_FILE))
}

impl TeddyStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let mut data: TeddyData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the teddy store: {error}"))?
        } else {
            TeddyData::default()
        };
        let store = Self {
            path,
            inner: Mutex::new(TeddyData::default()),
        };
        // A store with no kinds at all — a fresh shelf, or a
        // slice-1 file — grows the seed tree, and the seeding
        // is saved so the tree stands on disk from the start.
        if data.kinds.is_empty() {
            data.kinds = seed_kinds();
            store.save(&data)?;
        }
        *store.inner.lock().map_err(|_| "Teddy lock failed".to_string())? = data;
        Ok(store)
    }

    fn save(&self, data: &TeddyData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the teddy store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// A specimen as the roads show it, its kind and placement
    /// names resolved against the standing tree.
    pub fn specimen_json(&self, specimen: &Specimen) -> Value {
        match self.inner.lock() {
            Ok(data) => specimen_json_in(&data, specimen),
            Err(_) => specimen_json_in(&TeddyData::default(), specimen),
        }
    }

    /// How many specimens stand under a kind, whoever owns
    /// them — the keeper's working count.
    pub fn specimen_count(&self, kind_id: &str) -> usize {
        match self.inner.lock() {
            Ok(data) => data
                .specimens
                .iter()
                .filter(|specimen| specimen.kind_id.as_deref() == Some(kind_id))
                .count(),
            Err(_) => 0,
        }
    }

    /// Catalog a thing onto the owner's shelf: name it, tell
    /// its story, place it, and it stands. One photo stands
    /// once per owner — across all of the owner's specimens,
    /// primary and added photographs alike — and cataloging it
    /// again refuses, naming the specimen that already stands
    /// there. (That the photo truly stands on the pictures
    /// shelf is the routes layer's check, made against the
    /// Library before this is called.)
    pub fn catalog(
        &self,
        owner: &str,
        photo_path: &str,
        name: &str,
        story: &str,
        placement: CatalogPlacement,
        now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let name = valid_name(name)?;
        let story = valid_story(story)?;
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        if let Some(existing) = data.specimens.iter().find(|specimen| {
            specimen.owner == owner
                && TeddyData::photo_paths(specimen)
                    .iter()
                    .any(|path| path == &photo_path)
        }) {
            return Err(format!(
                "That photo already stands in your collection as {}.",
                existing.name
            ));
        }
        // Resolve the placement before anything stands, so a
        // refused shelf leaves no half-made kind behind.
        let kind_id = match &placement {
            CatalogPlacement::None => None,
            CatalogPlacement::Under(kind_id) => {
                if !data.kind_stands(kind_id) {
                    return Err(NO_SUCH_KIND.to_string());
                }
                Some(kind_id.clone())
            }
            CatalogPlacement::Propose {
                name,
                parent_id,
                line,
            } => {
                let (name, parent_id, line) =
                    data.validate_new_kind(name, parent_id.as_deref(), line)?;
                let kind = data.stand_proposed_kind(&owner, name, parent_id, line, now);
                Some(kind.id)
            }
        };
        let specimen = Specimen {
            id: Uuid::new_v4().to_string(),
            owner: owner.clone(),
            photo_path,
            name,
            story,
            cataloged_at: now,
            portrait_state: "none".to_string(),
            portrait_queued_at: None,
            kind_id: kind_id.clone(),
            extra_photos: Vec::new(),
            placement: Vec::new(),
            merged_names: Vec::new(),
        };
        data.specimens.push(specimen.clone());
        if let Some(kind_id) = &kind_id {
            if let Some(kind) = data.kinds.iter_mut().find(|kind| &kind.id == kind_id) {
                if kind.first_cataloger.is_none() {
                    kind.first_cataloger = Some(owner.clone());
                }
            }
            let index = data.specimens.len() - 1;
            data.specimens[index].placement.push(PlacementMove {
                from_kind_id: None,
                to_kind_id: kind_id.clone(),
                by: owner.clone(),
                at: now,
            });
        }
        let cataloged = data.specimens.last().expect("just cataloged").clone();
        self.save(&data)?;
        Ok(cataloged)
    }

    /// The shelf as one member sees it: their own specimens
    /// and their family circle's, newest first. Everyone else's
    /// shelf does not exist from here.
    pub fn visible(&self, viewer: &str, circle: &[String]) -> AppResult<Vec<Specimen>> {
        let viewer = normalize(viewer);
        let circle: Vec<String> = circle.iter().map(|name| normalize(name)).collect();
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut shown: Vec<Specimen> = data
            .specimens
            .iter()
            .filter(|specimen| {
                specimen.owner == viewer || circle.iter().any(|name| name == &specimen.owner)
            })
            .cloned()
            .collect();
        // Newest first; the sort is stable, so specimens that
        // share a moment keep their catalog order.
        shown.sort_by(|a, b| b.cataloged_at.cmp(&a.cataloged_at));
        Ok(shown)
    }

    /// Find one of the owner's own specimens, or refuse with
    /// the one no-oracle sentence — an unknown id and another
    /// member's id are the same answer.
    fn own<'a>(data: &'a mut TeddyData, owner: &str, id: &str) -> AppResult<&'a mut Specimen> {
        data.specimens
            .iter_mut()
            .find(|specimen| specimen.id == id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())
    }

    /// Rename a thing and retell its story. Owner only; the
    /// same name and story laws as cataloging.
    pub fn edit(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        story: &str,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let name = valid_name(name)?;
        let story = valid_story(story)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        specimen.name = name;
        specimen.story = story;
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Ask for the thing's portrait. Owner only. Idempotent:
    /// a thing already queued answers as it stands, keeping
    /// the first moment it was queued.
    pub fn queue_portrait(&self, owner: &str, id: &str, now: u64) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        if specimen.portrait_state != "queued" {
            specimen.portrait_state = "queued".to_string();
            specimen.portrait_queued_at = Some(now);
        }
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Take a thing off the shelf. Owner only. Only the record
    /// goes — the photo is the Library's and is never touched.
    pub fn drop(&self, owner: &str, id: &str) -> AppResult<()> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let before = data.specimens.len();
        data.specimens
            .retain(|specimen| !(specimen.id == id && specimen.owner == owner));
        if data.specimens.len() == before {
            return Err(NO_SUCH_SPECIMEN.to_string());
        }
        self.save(&data)
    }

    /// Propose a new kind: its name, the shelf it belongs to,
    /// one line on what makes it itself. The kind stands at
    /// once, marked proposed, with its proposer as its first
    /// cataloger; a keeper's confirmation is a later act.
    pub fn propose_kind(
        &self,
        proposer: &str,
        name: &str,
        parent_id: Option<String>,
        line: &str,
        now: u64,
    ) -> AppResult<Kind> {
        let proposer = normalize(proposer);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let (name, parent_id, line) =
            data.validate_new_kind(name, parent_id.as_deref(), line)?;
        let kind = data.stand_proposed_kind(&proposer, name, parent_id, line, now);
        self.save(&data)?;
        Ok(kind)
    }

    /// Place one of the owner's specimens under a standing
    /// kind. Owner only. Placing it where it already stands
    /// answers as it stands, with no move recorded.
    pub fn place(&self, owner: &str, id: &str, kind_id: &str, now: u64) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let index = data
            .specimens
            .iter()
            .position(|specimen| specimen.id == id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        if !data.kind_stands(kind_id) {
            return Err(NO_SUCH_KIND.to_string());
        }
        if data.specimens[index].kind_id.as_deref() == Some(kind_id) {
            return Ok(data.specimens[index].clone());
        }
        let from = data.specimens[index].kind_id.clone();
        data.specimens[index].kind_id = Some(kind_id.to_string());
        data.specimens[index].placement.push(PlacementMove {
            from_kind_id: from,
            to_kind_id: kind_id.to_string(),
            by: owner.clone(),
            at: now,
        });
        if let Some(kind) = data.kinds.iter_mut().find(|kind| kind.id == kind_id) {
            if kind.first_cataloger.is_none() {
                kind.first_cataloger = Some(owner);
            }
        }
        let specimen = data.specimens[index].clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Add another photograph of the same thing — a thing may
    /// be photographed again as it ages, and the card keeps its
    /// years. Owner only. A photograph stands once in the
    /// owner's whole collection.
    pub fn add_photo(
        &self,
        owner: &str,
        id: &str,
        photo_path: &str,
        now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let index = data
            .specimens
            .iter()
            .position(|specimen| specimen.id == id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        if TeddyData::photo_paths(&data.specimens[index])
            .iter()
            .any(|path| path == &photo_path)
        {
            return Err("That photo already stands with this thing.".to_string());
        }
        if let Some(other) = data.specimens.iter().find(|specimen| {
            specimen.owner == owner
                && specimen.id != id
                && TeddyData::photo_paths(specimen)
                    .iter()
                    .any(|path| path == &photo_path)
        }) {
            return Err(format!(
                "That photo already stands in your collection as {}.",
                other.name
            ));
        }
        data.specimens[index].extra_photos.push(SpecimenPhoto {
            path: photo_path,
            added_at: now,
        });
        let specimen = data.specimens[index].clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Merge one of the owner's specimens into another of the
    /// same owner's: the survivor keeps its own photographs
    /// first and takes the folded-in thing's photographs it
    /// does not already carry, the folded-in thing's name
    /// stands in the survivor's merged names, and a portrait
    /// ask the survivor never made is inherited. The folded-in
    /// record is removed. A specimen is never merged into
    /// another person's specimen.
    pub fn merge_specimens(
        &self,
        owner: &str,
        from_id: &str,
        into_id: &str,
        _now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let from_index = data
            .specimens
            .iter()
            .position(|specimen| specimen.id == from_id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        let into_index = data
            .specimens
            .iter()
            .position(|specimen| specimen.id == into_id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        if from_id == into_id {
            return Err("A thing cannot be merged into itself.".to_string());
        }
        let from = data.specimens.remove(from_index);
        let into_index = if from_index < into_index {
            into_index - 1
        } else {
            into_index
        };
        let survivor = &mut data.specimens[into_index];
        // The survivor's photographs in order, then the
        // folded-in thing's photographs not already present;
        // the folded-in primary carries its cataloged moment.
        let mut combined: Vec<SpecimenPhoto> = vec![SpecimenPhoto {
            path: survivor.photo_path.clone(),
            added_at: survivor.cataloged_at,
        }];
        combined.extend(survivor.extra_photos.iter().cloned());
        let mut from_photos = vec![SpecimenPhoto {
            path: from.photo_path.clone(),
            added_at: from.cataloged_at,
        }];
        from_photos.extend(from.extra_photos.iter().cloned());
        for photo in from_photos {
            if !combined.iter().any(|standing| standing.path == photo.path) {
                combined.push(photo);
            }
        }
        survivor.extra_photos = combined.split_off(1);
        let mut merged_names = survivor.merged_names.clone();
        merged_names.push(from.name.clone());
        merged_names.extend(from.merged_names.iter().cloned());
        survivor.merged_names = merged_names;
        if survivor.portrait_state == "none" && from.portrait_state == "queued" {
            survivor.portrait_state = "queued".to_string();
            survivor.portrait_queued_at = from.portrait_queued_at;
        }
        let survivor = survivor.clone();
        self.save(&data)?;
        Ok(survivor)
    }

    /// Confirm a proposed kind — a keeper's act. The keeper
    /// may rename it and re-place it in the same act; the
    /// proposer's specimens are never touched, only the shelf
    /// they stand on is settled.
    pub fn confirm_kind(
        &self,
        keeper: &str,
        id: &str,
        new_name: Option<String>,
        new_parent_id: Option<String>,
        now: u64,
    ) -> AppResult<Kind> {
        let keeper = normalize(keeper);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let index = data
            .kind_index(id)
            .filter(|index| data.kinds[*index].status != "merged")
            .ok_or_else(|| NO_SUCH_KIND.to_string())?;
        if data.kinds[index].status == "confirmed" {
            return Err("That kind already stands confirmed.".to_string());
        }
        let effective_parent = match &new_parent_id {
            Some(parent_id) => Some(parent_id.clone()),
            None => data.kinds[index].parent_id.clone(),
        };
        if let Some(parent_id) = &new_parent_id {
            if !data.kind_stands(parent_id) {
                return Err(NO_SUCH_KIND.to_string());
            }
            if data.is_self_or_descendant(id, parent_id) {
                return Err("A shelf cannot stand inside itself.".to_string());
            }
        }
        let effective_name = match &new_name {
            Some(name) => valid_kind_name(name)?,
            None => data.kinds[index].name.clone(),
        };
        if new_name.is_some() || new_parent_id.is_some() {
            if data.sibling_stands(
                effective_parent.as_deref(),
                &effective_name,
                Some(id),
            ) {
                return Err("A shelf by that name already stands here.".to_string());
            }
        }
        let kind = &mut data.kinds[index];
        kind.name = effective_name;
        kind.parent_id = effective_parent;
        kind.status = "confirmed".to_string();
        kind.confirmed_by = Some(keeper);
        kind.confirmed_at = Some(now);
        let kind = kind.clone();
        self.save(&data)?;
        Ok(kind)
    }

    /// Merge one kind into another — a keeper's act. Every
    /// specimen standing under the folded-in kind moves to the
    /// standing kind, the move recorded on each specimen with
    /// the keeper's name; the folded-in kind stands retired.
    pub fn merge_kinds(
        &self,
        keeper: &str,
        from_id: &str,
        into_id: &str,
        now: u64,
    ) -> AppResult<Kind> {
        let keeper = normalize(keeper);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        if !data.kind_stands(from_id) {
            return Err(NO_SUCH_KIND.to_string());
        }
        if !data.kind_stands(into_id) {
            return Err(NO_SUCH_KIND.to_string());
        }
        if from_id == into_id {
            return Err("A shelf cannot be merged into itself.".to_string());
        }
        if data.is_self_or_descendant(from_id, into_id) {
            return Err("A shelf cannot be merged into its own child.".to_string());
        }
        for specimen in data.specimens.iter_mut() {
            if specimen.kind_id.as_deref() == Some(from_id) {
                specimen.kind_id = Some(into_id.to_string());
                specimen.placement.push(PlacementMove {
                    from_kind_id: Some(from_id.to_string()),
                    to_kind_id: into_id.to_string(),
                    by: keeper.clone(),
                    at: now,
                });
            }
        }
        let from_index = data.kind_index(from_id).expect("from kind stands");
        data.kinds[from_index].status = "merged".to_string();
        data.kinds[from_index].merged_into = Some(into_id.to_string());
        let into = data
            .kinds
            .iter()
            .find(|kind| kind.id == into_id)
            .expect("into kind stands")
            .clone();
        self.save(&data)?;
        Ok(into)
    }

    /// Open kind-keeping to a member. Idempotent: a standing
    /// keeper stands.
    pub fn grant_keeper(&self, member: &str) -> AppResult<Vec<String>> {
        let member = normalize(member);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        if !data.keepers.contains(&member) {
            data.keepers.push(member);
            self.save(&data)?;
        }
        Ok(data.keepers.clone())
    }

    /// Lift a member's kind-keeping. Idempotent: a member who
    /// does not keep kinds has nothing lifted.
    pub fn lift_keeper(&self, member: &str) -> AppResult<Vec<String>> {
        let member = normalize(member);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        if data.keepers.contains(&member) {
            data.keepers.retain(|keeper| keeper != &member);
            self.save(&data)?;
        }
        Ok(data.keepers.clone())
    }

    /// The standing kind-keepers, in the order they were
    /// granted.
    pub fn keepers(&self) -> Vec<String> {
        match self.inner.lock() {
            Ok(data) => data.keepers.clone(),
            Err(_) => Vec::new(),
        }
    }

    /// Whether a member keeps kinds: a founding member by
    /// birth, or a member the founders have granted it to.
    pub fn is_keeper(&self, name: &str, founding: bool) -> bool {
        if founding {
            return true;
        }
        let name = normalize(name);
        match self.inner.lock() {
            Ok(data) => data.keepers.contains(&name),
            Err(_) => false,
        }
    }

    /// The whole tree as one member sees it: every standing
    /// kind in stored order, each with the count of specimens
    /// under it that this member may see — their own and their
    /// family circle's, under the shelf's visibility rule.
    pub fn tree(&self, viewer: &str, circle: &[String]) -> AppResult<Vec<(Kind, usize)>> {
        let viewer = normalize(viewer);
        let circle: Vec<String> = circle.iter().map(|name| normalize(name)).collect();
        let visible_owner = |owner: &str| {
            owner == viewer || circle.iter().any(|name| name == owner)
        };
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        Ok(data
            .kinds
            .iter()
            .filter(|kind| kind.status != "merged")
            .map(|kind| {
                let count = data
                    .specimens
                    .iter()
                    .filter(|specimen| {
                        specimen.kind_id.as_deref() == Some(kind.id.as_str())
                            && visible_owner(&specimen.owner)
                    })
                    .count();
                (kind.clone(), count)
            })
            .collect())
    }

    /// One kind's page: the kind, its count, its standing
    /// children with their counts, and the specimens standing
    /// directly under it that this member may see, newest
    /// first. Counts follow the shelf's visibility rule.
    pub fn kind_page(
        &self,
        viewer: &str,
        circle: &[String],
        id: &str,
    ) -> AppResult<(Kind, usize, Vec<(Kind, usize)>, Vec<Specimen>)> {
        let viewer = normalize(viewer);
        let circle: Vec<String> = circle.iter().map(|name| normalize(name)).collect();
        let visible_owner = |owner: &str| {
            owner == viewer || circle.iter().any(|name| name == owner)
        };
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let kind = data
            .kinds
            .iter()
            .find(|kind| kind.id == id && kind.status != "merged")
            .cloned()
            .ok_or_else(|| NO_SUCH_KIND.to_string())?;
        let count_for = |data: &TeddyData, kind_id: &str| {
            data.specimens
                .iter()
                .filter(|specimen| {
                    specimen.kind_id.as_deref() == Some(kind_id)
                        && visible_owner(&specimen.owner)
                })
                .count()
        };
        let count = count_for(&data, id);
        let children: Vec<(Kind, usize)> = data
            .kinds
            .iter()
            .filter(|child| {
                child.status != "merged" && child.parent_id.as_deref() == Some(id)
            })
            .map(|child| (child.clone(), count_for(&data, &child.id)))
            .collect();
        let mut specimens: Vec<Specimen> = data
            .specimens
            .iter()
            .filter(|specimen| {
                specimen.kind_id.as_deref() == Some(id) && visible_owner(&specimen.owner)
            })
            .cloned()
            .collect();
        specimens.sort_by(|a, b| b.cataloged_at.cmp(&a.cataloged_at));
        Ok((kind, count, children, specimens))
    }

    /// The kind queue: every proposed kind, oldest first, each
    /// with the keeper's working count — every specimen
    /// standing under it, whoever owns it.
    pub fn proposals(&self) -> AppResult<Vec<(Kind, usize)>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut proposed: Vec<(Kind, usize)> = data
            .kinds
            .iter()
            .filter(|kind| kind.status == "proposed")
            .map(|kind| {
                let count = data
                    .specimens
                    .iter()
                    .filter(|specimen| specimen.kind_id.as_deref() == Some(kind.id.as_str()))
                    .count();
                (kind.clone(), count)
            })
            .collect();
        proposed.sort_by(|a, b| a.0.created_at.cmp(&b.0.created_at));
        Ok(proposed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, TeddyStore) {
        let dir = tempdir().expect("tempdir");
        let store =
            TeddyStore::load_from_path(dir.path().join("teddy.json")).expect("teddy store");
        (dir, store)
    }

    #[test]
    fn catalog_stands_a_specimen_on_the_shelf() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "teddy.jpg",
                "  Sir Buttons  ",
                "A bear of great dignity.",
                CatalogPlacement::None,
                100,
            )
            .expect("catalog");
        assert_eq!(specimen.owner, "scarlett");
        assert_eq!(specimen.name, "Sir Buttons");
        assert_eq!(specimen.story, "A bear of great dignity.");
        assert_eq!(specimen.photo_path, "teddy.jpg");
        assert_eq!(specimen.cataloged_at, 100);
        assert_eq!(specimen.portrait_state, "none");
        assert_eq!(specimen.portrait_queued_at, None);
        assert_eq!(specimen.kind_id, None);
        assert!(specimen.extra_photos.is_empty());
        assert!(specimen.placement.is_empty());
        assert!(specimen.merged_names.is_empty());
        assert!(!specimen.id.is_empty());
        let shown = store.specimen_json(&specimen);
        assert_eq!(shown["name"], "Sir Buttons");
        assert_eq!(shown["portrait"]["state"], "none");
        assert_eq!(shown["portrait"]["queued_at"], Value::Null);
        assert_eq!(shown["kind"], Value::Null);
        assert_eq!(shown["kind_id"], Value::Null);
        assert_eq!(shown["photos"].as_array().expect("photos").len(), 1);
        assert_eq!(shown["photos"][0]["path"], "teddy.jpg");
        assert_eq!(shown["photos"][0]["added_at"], 100);
        let visible = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, specimen.id);
    }

    #[test]
    fn catalog_refuses_in_plain_words() {
        let (_dir, store) = store();
        // No name at all — and a name of only spaces is no name.
        assert_eq!(
            store
                .catalog("scarlett", "a.jpg", "", "story", CatalogPlacement::None, 1)
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        assert_eq!(
            store
                .catalog("scarlett", "a.jpg", "   ", "story", CatalogPlacement::None, 1)
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        // A name past the cap.
        let long_name = "n".repeat(NAME_MAX_CHARS + 1);
        assert_eq!(
            store
                .catalog(
                    "scarlett",
                    "a.jpg",
                    &long_name,
                    "story",
                    CatalogPlacement::None,
                    1
                )
                .expect_err("must refuse"),
            "That name is too long. A name is a few words."
        );
        // A name exactly at the cap stands.
        let at_cap = "n".repeat(NAME_MAX_CHARS);
        store
            .catalog("scarlett", "a.jpg", &at_cap, "story", CatalogPlacement::None, 1)
            .expect("at the cap stands");
        // A story past the cap.
        let long_story = "s".repeat(STORY_MAX_CHARS + 1);
        assert_eq!(
            store
                .catalog(
                    "scarlett",
                    "b.jpg",
                    "Name",
                    &long_story,
                    CatalogPlacement::None,
                    1
                )
                .expect_err("must refuse"),
            "That story is too long. Tell the heart of it."
        );
        // Only the at-cap specimen ever stood.
        assert_eq!(store.visible("scarlett", &[]).expect("visible").len(), 1);
    }

    #[test]
    fn the_same_photo_stands_once_and_the_refusal_names_it() {
        let (_dir, store) = store();
        store
            .catalog(
                "scarlett",
                "teddy.jpg",
                "Sir Buttons",
                "story",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        assert_eq!(
            store
                .catalog(
                    "scarlett",
                    "teddy.jpg",
                    "Another Name",
                    "story",
                    CatalogPlacement::None,
                    2
                )
                .expect_err("must refuse"),
            "That photo already stands in your collection as Sir Buttons."
        );
        // Another member may catalog the same photo path on
        // their own shelf — the rule is per owner.
        store
            .catalog(
                "maxwell",
                "teddy.jpg",
                "Buttons, Esq.",
                "story",
                CatalogPlacement::None,
                2,
            )
            .expect("another owner's shelf is their own");
    }

    #[test]
    fn visible_shows_own_and_circle_newest_first_and_hides_strangers() {
        let (_dir, store) = store();
        store
            .catalog("scarlett", "a.jpg", "First", "s", CatalogPlacement::None, 100)
            .expect("catalog");
        store
            .catalog("maxwell", "b.jpg", "Second", "s", CatalogPlacement::None, 200)
            .expect("catalog");
        store
            .catalog("stranger", "c.jpg", "Hidden", "s", CatalogPlacement::None, 300)
            .expect("catalog");
        store
            .catalog("scarlett", "d.jpg", "Third", "s", CatalogPlacement::None, 400)
            .expect("catalog");
        let circle = vec!["maxwell".to_string()];
        let shown = store.visible("scarlett", &circle).expect("visible");
        let names: Vec<&str> = shown.iter().map(|specimen| specimen.name.as_str()).collect();
        assert_eq!(names, vec!["Third", "Second", "First"]);
        // The stranger sees only their own shelf.
        let shown = store.visible("stranger", &[]).expect("visible");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].name, "Hidden");
    }

    #[test]
    fn edit_is_owner_only_with_one_sentence_for_unknown_and_foreign() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Old Name",
                "old story",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        let edited = store
            .edit("scarlett", &specimen.id, "New Name", "new story")
            .expect("edit");
        assert_eq!(edited.name, "New Name");
        assert_eq!(edited.story, "new story");
        // An unknown id and another member's id answer the
        // same sentence — no oracle.
        assert_eq!(
            store
                .edit("scarlett", "no-such-id", "Name", "story")
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .edit("maxwell", &specimen.id, "Name", "story")
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        // The edit laws are the catalog laws.
        assert_eq!(
            store
                .edit("scarlett", &specimen.id, "  ", "story")
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        // And the standing record never moved under the refusals.
        let shown = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(shown[0].name, "New Name");
    }

    #[test]
    fn portrait_queue_is_idempotent_and_keeps_the_first_moment() {
        let (_dir, store) = store();
        let specimen = store
            .catalog("scarlett", "a.jpg", "Sir Buttons", "s", CatalogPlacement::None, 1)
            .expect("catalog");
        let queued = store
            .queue_portrait("scarlett", &specimen.id, 500)
            .expect("queue");
        assert_eq!(queued.portrait_state, "queued");
        assert_eq!(queued.portrait_queued_at, Some(500));
        let again = store
            .queue_portrait("scarlett", &specimen.id, 900)
            .expect("queue again");
        assert_eq!(again.portrait_state, "queued");
        assert_eq!(again.portrait_queued_at, Some(500));
        assert_eq!(
            store
                .queue_portrait("maxwell", &specimen.id, 1000)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .queue_portrait("scarlett", "no-such-id", 1000)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
    }

    #[test]
    fn drop_removes_only_that_record() {
        let (_dir, store) = store();
        let first = store
            .catalog("scarlett", "a.jpg", "First", "s", CatalogPlacement::None, 1)
            .expect("catalog");
        store
            .catalog("scarlett", "b.jpg", "Second", "s", CatalogPlacement::None, 2)
            .expect("catalog");
        store
            .catalog("maxwell", "a.jpg", "Not Hers", "s", CatalogPlacement::None, 3)
            .expect("catalog");
        // Another member cannot drop it, and an unknown id is
        // the same sentence.
        assert_eq!(
            store.drop("maxwell", &first.id).expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store.drop("scarlett", "no-such-id").expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        store.drop("scarlett", &first.id).expect("drop");
        let shown = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].name, "Second");
        // Dropping it again is the no-oracle sentence, and the
        // other owner's record of the same photo path stands.
        assert_eq!(
            store.drop("scarlett", &first.id).expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(store.visible("maxwell", &[]).expect("visible").len(), 1);
    }

    #[test]
    fn the_seed_tree_stands() {
        let (_dir, store) = store();
        let tree = store.tree("scarlett", &[]).expect("tree");
        assert_eq!(tree.len(), 32);
        let by_id = |id: &str| {
            tree.iter()
                .find(|(kind, _)| kind.id == id)
                .map(|(kind, _)| kind.clone())
                .unwrap_or_else(|| panic!("{id} stands"))
        };
        // The three great limbs stand parentless.
        for limb in ["kind:made-things", "kind:grown-things", "kind:found-things"] {
            let kind = by_id(limb);
            assert_eq!(kind.parent_id, None, "{limb}");
            assert_eq!(kind.status, "confirmed");
            assert_eq!(kind.proposed_by, None);
            assert_eq!(kind.first_cataloger, None);
            assert_eq!(kind.created_at, 0);
            assert!(!kind.line.is_empty());
        }
        // Brown Bear Stuffy stands under Bears under Stuffed
        // Animals under Made Things.
        assert_eq!(
            by_id("kind:brown-bear-stuffy").parent_id.as_deref(),
            Some("kind:bears")
        );
        assert_eq!(
            by_id("kind:bears").parent_id.as_deref(),
            Some("kind:stuffed-animals")
        );
        assert_eq!(
            by_id("kind:stuffed-animals").parent_id.as_deref(),
            Some("kind:made-things")
        );
        assert_eq!(
            by_id("kind:cast-iron-pan").parent_id.as_deref(),
            Some("kind:kitchen-things")
        );
        assert_eq!(
            by_id("kind:spiral-shell").parent_id.as_deref(),
            Some("kind:rocks-and-shells")
        );
        // A fresh store counts nothing anywhere.
        assert!(tree.iter().all(|(_, count)| *count == 0));
    }

    #[test]
    fn a_slice_one_file_loads_unchanged() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("teddy.json");
        // A slice-1-shaped record: no kinds, no keepers, and a
        // specimen with none of the slice-2 fields.
        std::fs::write(
            &path,
            r#"{"specimens":[{"id":"s1","owner":"scarlett","photo_path":"old.jpg","name":"Old Bear","story":"from before","cataloged_at":42,"portrait_state":"queued","portrait_queued_at":50}]}"#,
        )
        .expect("write slice-1 file");
        let store = TeddyStore::load_from_path(path).expect("load");
        let visible = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(visible.len(), 1);
        let specimen = &visible[0];
        assert_eq!(specimen.kind_id, None);
        assert!(specimen.extra_photos.is_empty());
        assert!(specimen.placement.is_empty());
        assert!(specimen.merged_names.is_empty());
        let shown = store.specimen_json(specimen);
        assert_eq!(shown["kind"], Value::Null);
        assert_eq!(shown["photos"].as_array().expect("photos").len(), 1);
        assert_eq!(shown["photos"][0]["added_at"], 42);
        assert_eq!(shown["portrait"]["state"], "queued");
        // And the seed tree grew into the old file's store.
        assert_eq!(store.tree("scarlett", &[]).expect("tree").len(), 32);
    }

    #[test]
    fn catalog_under_a_seed_kind_sets_first_cataloger_and_placement() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::Under("kind:bears".to_string()),
                100,
            )
            .expect("catalog");
        assert_eq!(specimen.kind_id.as_deref(), Some("kind:bears"));
        assert_eq!(specimen.placement.len(), 1);
        let moved = &specimen.placement[0];
        assert_eq!(moved.from_kind_id, None);
        assert_eq!(moved.to_kind_id, "kind:bears");
        assert_eq!(moved.by, "scarlett");
        assert_eq!(moved.at, 100);
        let (_, _, _, _) = store
            .kind_page("scarlett", &[], "kind:bears")
            .expect("kind page");
        let tree = store.tree("scarlett", &[]).expect("tree");
        let bears = tree
            .iter()
            .find(|(kind, _)| kind.id == "kind:bears")
            .expect("bears");
        assert_eq!(bears.0.first_cataloger.as_deref(), Some("scarlett"));
        assert_eq!(bears.1, 1);
        // The enriched view names the kind and the move.
        let shown = store.specimen_json(&specimen);
        assert_eq!(shown["kind"]["id"], "kind:bears");
        assert_eq!(shown["kind"]["name"], "Bears");
        assert_eq!(shown["kind"]["status"], "confirmed");
        assert_eq!(shown["placement"][0]["from_name"], Value::Null);
        assert_eq!(shown["placement"][0]["to_name"], "Bears");
        // An unknown or merged shelf refuses with the shelf
        // sentence, and no specimen stands.
        assert_eq!(
            store
                .catalog(
                    "scarlett",
                    "x.jpg",
                    "X",
                    "s",
                    CatalogPlacement::Under("kind:nope".to_string()),
                    101,
                )
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
        assert_eq!(store.visible("scarlett", &[]).expect("visible").len(), 1);
    }

    #[test]
    fn propose_then_place_and_every_propose_refusal() {
        let (_dir, store) = store();
        // No parent shelf at all.
        assert_eq!(
            store
                .propose_kind("scarlett", "Capybaras", None, "line", 1)
                .expect_err("must refuse"),
            "A new kind needs a shelf to stand on. Pick the shelf it belongs to."
        );
        // A parent that does not stand.
        assert_eq!(
            store
                .propose_kind(
                    "scarlett",
                    "Capybaras",
                    Some("kind:nope".to_string()),
                    "line",
                    1
                )
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
        // No name.
        assert_eq!(
            store
                .propose_kind(
                    "scarlett",
                    "  ",
                    Some("kind:stuffed-animals".to_string()),
                    "line",
                    1
                )
                .expect_err("must refuse"),
            "A kind needs its name first."
        );
        // A name past the cap.
        let long_name = "n".repeat(KIND_NAME_MAX_CHARS + 1);
        assert_eq!(
            store
                .propose_kind(
                    "scarlett",
                    &long_name,
                    Some("kind:stuffed-animals".to_string()),
                    "line",
                    1
                )
                .expect_err("must refuse"),
            "That name is too long. A kind's name is a few words."
        );
        // A line past the cap.
        let long_line = "l".repeat(KIND_LINE_MAX_CHARS + 1);
        assert_eq!(
            store
                .propose_kind(
                    "scarlett",
                    "Capybaras",
                    Some("kind:stuffed-animals".to_string()),
                    &long_line,
                    1
                )
                .expect_err("must refuse"),
            "That line is too long. One line is enough."
        );
        // A sibling by the same name already stands here.
        assert_eq!(
            store
                .propose_kind(
                    "scarlett",
                    " bears ",
                    Some("kind:stuffed-animals".to_string()),
                    "line",
                    1
                )
                .expect_err("must refuse"),
            "A shelf by that name already stands here."
        );
        // The proposal itself stands, proposed, with its
        // proposer as first cataloger.
        let kind = store
            .propose_kind(
                "scarlett",
                "Capybaras",
                Some("kind:stuffed-animals".to_string()),
                "Great round rodents, stuffed.",
                10,
            )
            .expect("propose");
        assert_eq!(kind.id, "kind:capybaras");
        assert_eq!(kind.status, "proposed");
        assert_eq!(kind.proposed_by.as_deref(), Some("scarlett"));
        assert_eq!(kind.first_cataloger.as_deref(), Some("scarlett"));
        assert_eq!(kind.created_at, 10);
        // A second proposal of the same name under the same
        // parent is a sibling too, even unconfirmed.
        assert_eq!(
            store
                .propose_kind(
                    "maxwell",
                    "Capybaras",
                    Some("kind:stuffed-animals".to_string()),
                    "line",
                    11
                )
                .expect_err("must refuse"),
            "A shelf by that name already stands here."
        );
        // Cataloging under the proposed kind stands at once,
        // and the specimen's view says the kind is proposed.
        let specimen = store
            .catalog(
                "scarlett",
                "capy.jpg",
                "Captain",
                "s",
                CatalogPlacement::Under(kind.id.clone()),
                20,
            )
            .expect("catalog under proposed");
        let shown = store.specimen_json(&specimen);
        assert_eq!(shown["kind"]["status"], "proposed");
        assert_eq!(shown["kind"]["name"], "Capybaras");
        // Propose-then-place in one catalog breath.
        let placed = store
            .catalog(
                "maxwell",
                "axo.jpg",
                "Azul",
                "s",
                CatalogPlacement::Propose {
                    name: "Axolotls".to_string(),
                    parent_id: Some("kind:stuffed-animals".to_string()),
                    line: "Smiling salamanders, stuffed.".to_string(),
                },
                30,
            )
            .expect("propose then place");
        assert_eq!(placed.kind_id.as_deref(), Some("kind:axolotls"));
        assert_eq!(placed.placement.len(), 1);
        assert_eq!(placed.placement[0].by, "maxwell");
        // The queue reads oldest first, with the keeper's
        // working count of every specimen, whoever owns it.
        let proposals = store.proposals().expect("proposals");
        let ids: Vec<&str> = proposals.iter().map(|(kind, _)| kind.id.as_str()).collect();
        assert_eq!(ids, vec!["kind:capybaras", "kind:axolotls"]);
        assert_eq!(proposals[0].1, 1);
        assert_eq!(proposals[1].1, 1);
    }

    #[test]
    fn kind_id_collisions_take_suffixes() {
        let (_dir, store) = store();
        // "Bears!" folds to the same slug as the seed's Bears,
        // under a different parent, so the id takes a suffix.
        let kind = store
            .propose_kind(
                "scarlett",
                "Bears!",
                Some("kind:toys".to_string()),
                "line",
                1,
            )
            .expect("propose");
        assert_eq!(kind.id, "kind:bears-2");
    }

    #[test]
    fn confirm_renames_replaces_and_refuses_a_second_confirm() {
        let (_dir, store) = store();
        let kind = store
            .propose_kind(
                "scarlett",
                "Capybaras",
                Some("kind:stuffed-animals".to_string()),
                "line",
                10,
            )
            .expect("propose");
        let confirmed = store
            .confirm_kind(
                "maxwell",
                &kind.id,
                Some("Capybara Stuffies".to_string()),
                Some("kind:bears".to_string()),
                99,
            )
            .expect("confirm");
        assert_eq!(confirmed.id, kind.id, "the id never changes");
        assert_eq!(confirmed.name, "Capybara Stuffies");
        assert_eq!(confirmed.parent_id.as_deref(), Some("kind:bears"));
        assert_eq!(confirmed.status, "confirmed");
        assert_eq!(confirmed.confirmed_by.as_deref(), Some("maxwell"));
        assert_eq!(confirmed.confirmed_at, Some(99));
        // A confirmed kind refuses a second confirmation.
        assert_eq!(
            store
                .confirm_kind("maxwell", &kind.id, None, None, 100)
                .expect_err("must refuse"),
            "That kind already stands confirmed."
        );
        // An unknown kind is the shelf sentence.
        assert_eq!(
            store
                .confirm_kind("maxwell", "kind:nope", None, None, 100)
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
        // A rename onto a standing sibling refuses.
        let other = store
            .propose_kind(
                "scarlett",
                "Wombats",
                Some("kind:stuffed-animals".to_string()),
                "line",
                20,
            )
            .expect("propose");
        assert_eq!(
            store
                .confirm_kind(
                    "maxwell",
                    &other.id,
                    Some("Bears".to_string()),
                    None,
                    100,
                )
                .expect_err("must refuse"),
            "A shelf by that name already stands here."
        );
    }

    #[test]
    fn cycle_refusals_hold_the_tree_upright() {
        let (_dir, store) = store();
        // Confirm re-placing a kind inside its own descendant.
        let kind = store
            .propose_kind(
                "scarlett",
                "Rodents",
                Some("kind:stuffed-animals".to_string()),
                "line",
                1,
            )
            .expect("propose");
        let child = store
            .propose_kind(
                "scarlett",
                "Capybaras",
                Some(kind.id.clone()),
                "line",
                2,
            )
            .expect("propose child");
        assert_eq!(
            store
                .confirm_kind("maxwell", &kind.id, None, Some(child.id.clone()), 3)
                .expect_err("must refuse"),
            "A shelf cannot stand inside itself."
        );
        // Re-placing a kind under itself is the same refusal.
        assert_eq!(
            store
                .confirm_kind("maxwell", &kind.id, None, Some(kind.id.clone()), 3)
                .expect_err("must refuse"),
            "A shelf cannot stand inside itself."
        );
        // Merging a kind into its own child refuses.
        assert_eq!(
            store
                .merge_kinds("maxwell", "kind:bears", "kind:brown-bear-stuffy", 3)
                .expect_err("must refuse"),
            "A shelf cannot be merged into its own child."
        );
        // Merging a kind into itself refuses.
        assert_eq!(
            store
                .merge_kinds("maxwell", "kind:bears", "kind:bears", 3)
                .expect_err("must refuse"),
            "A shelf cannot be merged into itself."
        );
    }

    #[test]
    fn kind_merge_moves_specimens_and_retires_the_from_kind() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::Under("kind:brown-bear-stuffy".to_string()),
                100,
            )
            .expect("catalog");
        let into = store
            .merge_kinds("maxwell", "kind:brown-bear-stuffy", "kind:bears", 500)
            .expect("merge kinds");
        assert_eq!(into.id, "kind:bears");
        // The specimen moved, and the move stands on its record
        // with the keeper's name.
        let shown = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(shown[0].id, specimen.id);
        assert_eq!(shown[0].kind_id.as_deref(), Some("kind:bears"));
        assert_eq!(shown[0].placement.len(), 2);
        let moved = &shown[0].placement[1];
        assert_eq!(moved.from_kind_id.as_deref(), Some("kind:brown-bear-stuffy"));
        assert_eq!(moved.to_kind_id, "kind:bears");
        assert_eq!(moved.by, "maxwell");
        assert_eq!(moved.at, 500);
        let view = store.specimen_json(&shown[0]);
        assert_eq!(view["placement"][1]["from_name"], "Brown Bear Stuffy");
        assert_eq!(view["placement"][1]["to_name"], "Bears");
        // The tree no longer shows the merged kind, its page is
        // the shelf sentence, and placing under it refuses.
        let tree = store.tree("scarlett", &[]).expect("tree");
        assert_eq!(tree.len(), 31);
        assert!(tree.iter().all(|(kind, _)| kind.id != "kind:brown-bear-stuffy"));
        assert_eq!(
            store
                .kind_page("scarlett", &[], "kind:brown-bear-stuffy")
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
        assert_eq!(
            store
                .place("scarlett", &specimen.id, "kind:brown-bear-stuffy", 600)
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
    }

    #[test]
    fn place_moves_and_same_place_answers_as_it_stands() {
        let (_dir, store) = store();
        let specimen = store
            .catalog("scarlett", "a.jpg", "Loose", "s", CatalogPlacement::None, 10)
            .expect("catalog");
        let placed = store
            .place("scarlett", &specimen.id, "kind:toys", 20)
            .expect("place");
        assert_eq!(placed.kind_id.as_deref(), Some("kind:toys"));
        assert_eq!(placed.placement.len(), 1);
        assert_eq!(placed.placement[0].from_kind_id, None);
        // Placing it where it already stands records no move.
        let again = store
            .place("scarlett", &specimen.id, "kind:toys", 30)
            .expect("place again");
        assert_eq!(again.placement.len(), 1);
        // The toys kind's first cataloger is the placer.
        let tree = store.tree("scarlett", &[]).expect("tree");
        let toys = tree
            .iter()
            .find(|(kind, _)| kind.id == "kind:toys")
            .expect("toys");
        assert_eq!(toys.0.first_cataloger.as_deref(), Some("scarlett"));
        // Owner only, the one sentence.
        assert_eq!(
            store
                .place("maxwell", &specimen.id, "kind:tools", 40)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        // An unknown shelf is the shelf sentence.
        assert_eq!(
            store
                .place("scarlett", &specimen.id, "kind:nope", 40)
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
    }

    #[test]
    fn add_photo_keeps_the_years_and_refuses_plainly() {
        let (_dir, store) = store();
        let specimen = store
            .catalog("scarlett", "a.jpg", "Barnaby", "s", CatalogPlacement::None, 100)
            .expect("catalog");
        let other = store
            .catalog("scarlett", "b.jpg", "Other", "s", CatalogPlacement::None, 110)
            .expect("catalog");
        // The primary again, on its own specimen.
        assert_eq!(
            store
                .add_photo("scarlett", &specimen.id, "a.jpg", 200)
                .expect_err("must refuse"),
            "That photo already stands with this thing."
        );
        // Another specimen's photo names that specimen.
        assert_eq!(
            store
                .add_photo("scarlett", &specimen.id, "b.jpg", 200)
                .expect_err("must refuse"),
            "That photo already stands in your collection as Other."
        );
        // Owner only.
        assert_eq!(
            store
                .add_photo("maxwell", &specimen.id, "c.jpg", 200)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        let grown = store
            .add_photo("scarlett", &specimen.id, "c.jpg", 200)
            .expect("add photo");
        assert_eq!(grown.extra_photos.len(), 1);
        assert_eq!(grown.extra_photos[0].added_at, 200);
        // The view carries both photographs with their years.
        let shown = store.specimen_json(&grown);
        let photos = shown["photos"].as_array().expect("photos");
        assert_eq!(photos.len(), 2);
        assert_eq!(photos[0]["added_at"], 100);
        assert_eq!(photos[1]["path"], "c.jpg");
        assert_eq!(photos[1]["added_at"], 200);
        // An added photo now stands in the collection: a fresh
        // catalog of it refuses, naming this specimen.
        assert_eq!(
            store
                .catalog(
                    "scarlett",
                    "c.jpg",
                    "Copy",
                    "s",
                    CatalogPlacement::None,
                    300
                )
                .expect_err("must refuse"),
            "That photo already stands in your collection as Barnaby."
        );
        let _ = other;
    }

    #[test]
    fn merge_specimens_folds_photos_names_and_the_portrait_ask() {
        let (_dir, store) = store();
        let young = store
            .catalog("scarlett", "young.jpg", "Barnaby", "s", CatalogPlacement::None, 100)
            .expect("catalog");
        let older = store
            .catalog(
                "scarlett",
                "older.jpg",
                "Barnaby Again",
                "s",
                CatalogPlacement::None,
                200,
            )
            .expect("catalog");
        store
            .add_photo("scarlett", &older.id, "older2.jpg", 250)
            .expect("add photo");
        store
            .queue_portrait("scarlett", &older.id, 300)
            .expect("queue portrait");
        // Merging a thing into itself refuses.
        assert_eq!(
            store
                .merge_specimens("scarlett", &young.id, &young.id, 400)
                .expect_err("must refuse"),
            "A thing cannot be merged into itself."
        );
        // Another member's specimen is the one sentence, both
        // ways.
        assert_eq!(
            store
                .merge_specimens("maxwell", &young.id, &older.id, 400)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .merge_specimens("scarlett", &young.id, "no-such-id", 400)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        let survivor = store
            .merge_specimens("scarlett", &older.id, &young.id, 400)
            .expect("merge");
        assert_eq!(survivor.id, young.id);
        assert_eq!(survivor.name, "Barnaby");
        // The survivor's photographs first, then the folded-in
        // thing's, each with its own year.
        assert_eq!(survivor.photo_path, "young.jpg");
        assert_eq!(survivor.extra_photos.len(), 2);
        assert_eq!(survivor.extra_photos[0].path, "older.jpg");
        assert_eq!(survivor.extra_photos[0].added_at, 200);
        assert_eq!(survivor.extra_photos[1].path, "older2.jpg");
        assert_eq!(survivor.extra_photos[1].added_at, 250);
        // The folded-in name stands in the merged names.
        assert_eq!(survivor.merged_names, vec!["Barnaby Again".to_string()]);
        // The portrait ask is inherited, with its first moment.
        assert_eq!(survivor.portrait_state, "queued");
        assert_eq!(survivor.portrait_queued_at, Some(300));
        // The folded-in record is gone.
        let visible = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, young.id);
        let shown = store.specimen_json(&visible[0]);
        assert_eq!(shown["photos"].as_array().expect("photos").len(), 3);
        assert_eq!(shown["merged_names"][0], "Barnaby Again");
    }

    #[test]
    fn tree_and_kind_page_counts_follow_visibility() {
        let (_dir, store) = store();
        store
            .catalog(
                "scarlett",
                "a.jpg",
                "Hers",
                "s",
                CatalogPlacement::Under("kind:bears".to_string()),
                100,
            )
            .expect("catalog");
        store
            .catalog(
                "stranger",
                "b.jpg",
                "Theirs",
                "s",
                CatalogPlacement::Under("kind:bears".to_string()),
                200,
            )
            .expect("catalog");
        // For scarlett, only her own bear counts; the stranger's
        // specimen is not counted for her, and is counted for
        // its owner.
        let tree = store.tree("scarlett", &[]).expect("tree");
        let bears = tree
            .iter()
            .find(|(kind, _)| kind.id == "kind:bears")
            .expect("bears");
        assert_eq!(bears.1, 1);
        let tree = store.tree("stranger", &[]).expect("tree");
        let bears = tree
            .iter()
            .find(|(kind, _)| kind.id == "kind:bears")
            .expect("bears");
        assert_eq!(bears.1, 1);
        // In her family circle, both count.
        let circle = vec!["stranger".to_string()];
        let tree = store.tree("scarlett", &circle).expect("tree");
        let bears = tree
            .iter()
            .find(|(kind, _)| kind.id == "kind:bears")
            .expect("bears");
        assert_eq!(bears.1, 2);
        // The kind page shows her only her own specimen, and
        // names its standing children.
        let (kind, count, children, specimens) = store
            .kind_page("scarlett", &[], "kind:bears")
            .expect("kind page");
        assert_eq!(kind.name, "Bears");
        assert_eq!(count, 1);
        assert_eq!(specimens.len(), 1);
        assert_eq!(specimens[0].name, "Hers");
        let child_ids: Vec<&str> = children.iter().map(|(kind, _)| kind.id.as_str()).collect();
        assert_eq!(
            child_ids,
            vec!["kind:brown-bear-stuffy", "kind:polar-bear-stuffy"]
        );
        // An unknown kind page is the shelf sentence.
        assert_eq!(
            store
                .kind_page("scarlett", &[], "kind:nope")
                .expect_err("must refuse"),
            NO_SUCH_KIND
        );
    }

    #[test]
    fn keeper_grants_are_idempotent_and_founders_keep_by_birth() {
        let (_dir, store) = store();
        assert!(!store.is_keeper("maxwell", false));
        assert!(store.is_keeper("maxwell", true), "founding keeps by birth");
        let keepers = store.grant_keeper("Maxwell ").expect("grant");
        assert_eq!(keepers, vec!["maxwell".to_string()]);
        assert!(store.is_keeper("maxwell", false));
        // Granting again changes nothing.
        let keepers = store.grant_keeper("maxwell").expect("grant again");
        assert_eq!(keepers.len(), 1);
        assert_eq!(store.keepers(), vec!["maxwell".to_string()]);
        // Lifting twice is just as quiet.
        let keepers = store.lift_keeper("maxwell").expect("lift");
        assert!(keepers.is_empty());
        assert!(!store.is_keeper("maxwell", false));
        let keepers = store.lift_keeper("maxwell").expect("lift again");
        assert!(keepers.is_empty());
    }
}
