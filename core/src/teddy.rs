//! TEDDY QUEST — the Catalog of Everything (TEDDY-QUEST.md
//! §8, slices 1–3): the catalog game. A member photographs a
//! real thing, gives it a name and a story, and it stands on
//! their shelf. Slice 1 is PRIVATE/FAMILY ONLY: a specimen is
//! visible to its owner and to the owner's family circle, and
//! to no one else. There is no public road of any kind and no
//! Table gate (slice 3).
//!
//! Slice 3 stands the public gate (§4): a photograph goes
//! public only through the Round Table. The owner — or, for a
//! child's collection, the child's linked parent, and no one
//! else — asks; the house's first look (crate::photoscreen)
//! flags what it sees and clears nothing; the ask opens a
//! photo case on the Table's own machinery, and the Table's
//! YES sets the photo on the public shelf while its NO holds
//! it back with the deciders' own kind words standing on the
//! owner's card. A member's flag takes a public photo down at
//! once, into a fresh case — or, where the flag says a child
//! could be known from it, into the Hunt's fast lane. The
//! owner or the parent may narrow a photo back to private at
//! any moment, instantly. A public specimen shows the world
//! only its cleared photographs; the rest of the collection
//! does not exist from out there.
//!
//! Slice 4 stands the game layer (§1, §5, §6): gentle quests
//! offered by members and answered by cataloging a thing —
//! no streak, no timer, no expiry, no count of anyone else's
//! answers, and no standing of any kind; family shelves with
//! shaped holes, a derivation over the tree and the shelf
//! that a reader's scope lights or leaves dark; piles on the
//! kind pages (§5) — a public count for grown readers, and
//! no number at all for a child; and the museum view (§6),
//! the public catalog as the porch will show it, which
//! `routes::teddy` pushes to the entrance whenever the
//! public shelf changes.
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
//! The portrait making (the last piece of §8, §2): the ask
//! now has somewhere to go. A portrait hand — a neighbour
//! process on the member's own node, speaking under the
//! bridge word (routes::teddy) — takes the queued asks one by
//! one. Before any photograph is released as work, the house's
//! first look (crate::photoscreen) reads it here as it does at
//! the public gate: a photograph the screen cannot read, or
//! one where a person may stand, is HELD — the ask stands
//! "held" with the soft words on the owner's card, and the
//! photograph's bytes never leave the node for a maker's hand.
//! The screen flags and holds; it never clears, here as there.
//! A made portrait lands on the pictures shelf like any
//! photograph (the Library's door, its strip, its index) under
//! `Portraits/`, and the record then stands "ready" with the
//! portrait's path, its moment, its maker's name, and the
//! count of makings. The portrait is the card art, never the
//! truth: every face shows it beside the original, under the
//! plain words "generated portrait", and the original is
//! always shown first. Asking again from "ready" queues a
//! re-making — the standing portrait stays on the card until
//! the new one lands. A portrait shows publicly only where
//! its specimen already stands public through the gate (§4):
//! it inherits the specimen's gate standing, and the museum
//! carries it beside the cleared photographs by the same key
//! law. The portrait's source is the specimen's newest
//! photograph — the thing as it most recently stands — so a
//! held ask's remedy is the design's own: photograph just the
//! thing, and ask again.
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
pub const QUEST_TEXT_MAX_CHARS: usize = 200;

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
    /// "none" | "queued" | "ready" | "held" — the portrait
    /// ask, as it stands: never asked, waiting for the
    /// portrait hand, standing made beside the photograph, or
    /// held back by the house's first look with its words in
    /// `portrait_held_reason`.
    pub portrait_state: String,
    #[serde(default)]
    pub portrait_queued_at: Option<u64>,
    /// The made portrait's path on the pictures shelf, when
    /// one stands. The portrait is a picture ON the shelf like
    /// any other — this record only names it.
    #[serde(default)]
    pub portrait_path: Option<String>,
    /// When the standing portrait was made.
    #[serde(default)]
    pub portrait_made_at: Option<u64>,
    /// The maker's name, as the hand that made it gave it.
    #[serde(default)]
    pub portrait_maker: Option<String>,
    /// How many portraits have been made for this thing —
    /// a re-making replaces the art, and the count remembers
    /// that it was re-made.
    #[serde(default)]
    pub portrait_makes: u32,
    /// The soft words when the ask stands held: why the
    /// house's first look would not release the photograph,
    /// spoken to be read by the owner (and, for a child, by
    /// parent and child together). Empty in every other state.
    #[serde(default)]
    pub portrait_held_reason: String,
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
    /// The public gate's standing on this specimen's
    /// photographs (slice 3, §4): one record per photograph
    /// that has ever been asked about. A photograph with no
    /// record stands private, as every photograph is born.
    #[serde(default)]
    pub publications: Vec<Publication>,
}

/// One photograph's standing at the public gate (slice 3,
/// §4): private, waiting before the Table, public, or held
/// back with the deciders' words. The record is the gate's
/// memory — who asked, which case judged it, who decided,
/// and the soft reason when the answer was no.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Publication {
    /// The photograph's path on the pictures shelf.
    pub path: String,
    /// "private" | "waiting" | "public" | "held".
    pub state: String,
    #[serde(default)]
    pub asked_by: Option<String>,
    #[serde(default)]
    pub asked_at: Option<u64>,
    /// The Table case judging (or that last judged) this
    /// photograph, when one stands.
    #[serde(default)]
    pub case_id: Option<u64>,
    #[serde(default)]
    pub decided_by: Option<String>,
    #[serde(default)]
    pub decided_at: Option<u64>,
    /// The soft words when the photo stands held — the
    /// deciding voter's reason, spoken to be read by the
    /// owner (and, for a child, by parent and child
    /// together). Empty in every other state.
    #[serde(default)]
    pub reason: String,
    /// The house first look's flag sentences from the last
    /// ask (§4.2 step 1). The screen flags; it never clears.
    #[serde(default)]
    pub flags: Vec<String>,
    /// The member whose flag took this photo down from the
    /// public shelf into a fresh look, when that is how it
    /// came before the Table.
    #[serde(default)]
    pub flagged_by: Option<String>,
}

impl Publication {
    fn fresh(path: &str) -> Self {
        Self {
            path: path.to_string(),
            state: "private".to_string(),
            asked_by: None,
            asked_at: None,
            case_id: None,
            decided_by: None,
            decided_at: None,
            reason: String::new(),
            flags: Vec::new(),
            flagged_by: None,
        }
    }
}

/// One gentle quest (§1): a small, kind errand — *find
/// something older than you* — offered by a member, to one
/// member or to the whole house, and answered by cataloging
/// a thing that answers it. A quest carries no streak, no
/// timer, and no expiry; it waits like a friend does.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Quest {
    pub id: String,
    pub text: String,
    /// The member who offered it; the founding set is the
    /// house's own and names no one.
    #[serde(default)]
    pub offered_by: Option<String>,
    /// The one member it stands for, when it was offered to
    /// someone in particular; open to the whole house when
    /// it names no one.
    #[serde(default)]
    pub offered_to: Option<String>,
    pub created_at: u64,
}

/// One member's answer to one quest: the specimen that
/// carries the quest's mark, and when it was answered. A
/// member answers a quest once — the mark stands on one
/// thing, and the thing's card names the quest forever.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct QuestAnswer {
    pub quest_id: String,
    pub member: String,
    pub specimen_id: String,
    pub at: u64,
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
    /// The quests (slice 4, §1), founding set first, then in
    /// the order members offered them.
    #[serde(default)]
    quests: Vec<Quest>,
    /// The answers, in the order they were given.
    #[serde(default)]
    quest_answers: Vec<QuestAnswer>,
    /// The next quest number: ids stand as "quest:{n}" and
    /// are never reused.
    #[serde(default)]
    next_quest: u64,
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
    (
        "Made Things",
        None,
        "Everything a person's hands have made.",
    ),
    (
        "Stuffed Animals",
        Some("Made Things"),
        "Soft friends, sewn and stuffed.",
    ),
    (
        "Bears",
        Some("Stuffed Animals"),
        "Every kind of stuffed bear.",
    ),
    (
        "Bunnies",
        Some("Stuffed Animals"),
        "Stuffed bunnies and rabbits.",
    ),
    (
        "Cats",
        Some("Stuffed Animals"),
        "Stuffed cats of every stripe.",
    ),
    (
        "Dogs",
        Some("Stuffed Animals"),
        "Stuffed dogs, loyal as the real ones.",
    ),
    ("Dolls", Some("Stuffed Animals"), "Dolls of cloth and care."),
    (
        "Brown Bear Stuffy",
        Some("Bears"),
        "A stuffed bear in brown.",
    ),
    (
        "Polar Bear Stuffy",
        Some("Bears"),
        "A stuffed bear in white, from the far north.",
    ),
    (
        "Bunny Stuffy",
        Some("Bunnies"),
        "One stuffed bunny, ears and all.",
    ),
    (
        "Cat Stuffy",
        Some("Cats"),
        "One stuffed cat, whiskers and all.",
    ),
    (
        "Dog Stuffy",
        Some("Dogs"),
        "One stuffed dog, ready to be loved.",
    ),
    ("Rag Doll", Some("Dolls"), "A doll of rags and stitches."),
    ("Toys", Some("Made Things"), "Things made for playing."),
    (
        "Wooden Train",
        Some("Toys"),
        "A train of wood that runs on imagination.",
    ),
    (
        "Building Blocks",
        Some("Toys"),
        "Blocks for building whatever comes to mind.",
    ),
    (
        "Tools",
        Some("Made Things"),
        "Things made for making and mending.",
    ),
    (
        "Claw Hammer",
        Some("Tools"),
        "A hammer with a claw for pulling nails.",
    ),
    (
        "Hand Plane",
        Some("Tools"),
        "A plane for smoothing wood by hand.",
    ),
    ("Instruments", Some("Made Things"), "Things made for music."),
    (
        "Acoustic Guitar",
        Some("Instruments"),
        "A guitar that sings without a plug.",
    ),
    (
        "Kitchen Things",
        Some("Made Things"),
        "The tools of the kitchen.",
    ),
    ("Teapot", Some("Kitchen Things"), "A pot for brewing tea."),
    (
        "Cast-Iron Pan",
        Some("Kitchen Things"),
        "A heavy pan that outlives its cook.",
    ),
    ("Grown Things", None, "Everything that grows on its own."),
    (
        "Plants",
        Some("Grown Things"),
        "Green things that grow in pots and gardens.",
    ),
    (
        "Monstera",
        Some("Plants"),
        "A plant with great split leaves.",
    ),
    ("Fern", Some("Plants"), "A plant of soft green fronds."),
    (
        "Found Things",
        None,
        "Everything the world left lying to be found.",
    ),
    (
        "Rocks and Shells",
        Some("Found Things"),
        "What the ground and the shore give up.",
    ),
    (
        "Smooth Stone",
        Some("Rocks and Shells"),
        "A stone worn smooth by water and time.",
    ),
    (
        "Spiral Shell",
        Some("Rocks and Shells"),
        "A shell that curls in a spiral.",
    ),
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

/// The founding set of quests (§1): the knight's four,
/// shipped with the game, offered by no one and standing
/// for everyone.
const FOUNDING_QUESTS: &[&str] = &[
    "Find something older than you.",
    "Find a red thing that rolls.",
    "Find a thing that was a gift.",
    "Find the softest thing in your house.",
];

fn seed_quests() -> Vec<Quest> {
    FOUNDING_QUESTS
        .iter()
        .enumerate()
        .map(|(index, text)| Quest {
            id: format!("quest:{}", index + 1),
            text: text.to_string(),
            offered_by: None,
            offered_to: None,
            created_at: 0,
        })
        .collect()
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
        data.kinds
            .iter()
            .find(|kind| &kind.id == kind_id)
            .map(|kind| {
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
    let publications: Vec<Value> = TeddyData::photo_paths(specimen)
        .iter()
        .map(|path| publication_json(specimen, path))
        .collect();
    // The quests this thing answers (slice 4, §1), in the
    // order it answered them: the mark stands on the card.
    let quests: Vec<Value> = data
        .quest_answers
        .iter()
        .filter(|answer| answer.specimen_id == specimen.id)
        .filter_map(|answer| {
            data.quests
                .iter()
                .find(|quest| quest.id == answer.quest_id)
                .map(|quest| {
                    json!({
                        "id": quest.id,
                        "text": quest.text,
                        "offered_by": quest.offered_by,
                    })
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
            "path": specimen.portrait_path,
            "made_at": specimen.portrait_made_at,
            "maker": specimen.portrait_maker,
            "makes": specimen.portrait_makes,
            "held_reason": specimen.portrait_held_reason,
            // The plain words every worded surface carries
            // beside the art (§2): nobody mistakes the
            // portrait for the photograph.
            "label": "generated portrait",
        },
        "photos": photos,
        "kind_id": specimen.kind_id,
        "kind": kind,
        "placement": placement,
        "merged_names": specimen.merged_names,
        "publications": publications,
        "quests": quests,
    })
}

/// One photograph's gate standing, as the roads show it. A
/// photograph with no record stands private, and answers so.
fn publication_json(specimen: &Specimen, path: &str) -> Value {
    match specimen
        .publications
        .iter()
        .find(|record| record.path == path)
    {
        Some(record) => json!({
            "path": record.path,
            "state": record.state,
            "asked_by": record.asked_by,
            "asked_at": record.asked_at,
            "case_id": record.case_id,
            "decided_by": record.decided_by,
            "decided_at": record.decided_at,
            "reason": record.reason,
            "flags": record.flags,
            "flagged_by": record.flagged_by,
        }),
        None => json!({
            "path": path,
            "state": "private",
            "asked_by": null,
            "asked_at": null,
            "case_id": null,
            "decided_by": null,
            "decided_at": null,
            "reason": "",
            "flags": [],
            "flagged_by": null,
        }),
    }
}

/// A specimen as the public shelf shows it (slice 3): only
/// its cleared photographs stand — their paths, their years,
/// and their gate records — and no other photograph of the
/// thing exists in this answer at all. The name, the story,
/// and the shelf it stands on are the catalog's public face,
/// as the design makes them (§1, §3.3).
fn public_specimen_json_in(data: &TeddyData, specimen: &Specimen) -> Value {
    let mut whole = specimen_json_in(data, specimen);
    let public_paths: Vec<String> = TeddyData::photo_paths(specimen)
        .into_iter()
        .filter(|path| {
            specimen
                .publications
                .iter()
                .any(|record| &record.path == path && record.state == "public")
        })
        .collect();
    let photos: Vec<Value> = whole["photos"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|photo| {
            photo["path"]
                .as_str()
                .map(|path| public_paths.iter().any(|held| held == path))
                .unwrap_or(false)
        })
        .collect();
    if let Some(first) = public_paths.first() {
        whole["photo_path"] = Value::String(first.clone());
    }
    whole["photos"] = Value::Array(photos);
    whole["publications"] = Value::Array(
        whole["publications"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|record| record["state"] == Value::String("public".to_string()))
            .collect(),
    );
    // The portrait inherits the specimen's gate standing
    // (§2 + §4): its path stands in a public answer only when
    // the portrait stands made AND at least one of the thing's
    // own photographs stands cleared beside it — the portrait
    // never appears without its original reachable in the same
    // breath, and a portrait of an ungated specimen is never
    // public. In every other case the public answer names no
    // portrait path at all.
    if !(specimen.portrait_state == "ready" && !public_paths.is_empty()) {
        whole["portrait"]["path"] = Value::Null;
    }
    whole["public"] = Value::Bool(true);
    whole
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

/// A quest as the Teddy roads show it, with the reader's
/// own answer standing on it when they have answered — the
/// mark, never a count of anyone else's answers (§1).
pub fn quest_json(quest: &Quest, answer: Option<Value>) -> Value {
    json!({
        "id": quest.id,
        "text": quest.text,
        "offered_by": quest.offered_by,
        "offered_to": quest.offered_to,
        "created_at": quest.created_at,
        "answered": answer,
    })
}

/// The museum key of one photograph (§6): the SHA-256 hex of
/// "{owner}\n{photo_path}" — the porch names a cleared
/// photograph by this key and by nothing else.
pub fn museum_photo_key(owner: &str, photo_path: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("{owner}\n{photo_path}").as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// The museum view over the store (§6): the public catalog
/// as the porch shows it. A kind stands in the museum when
/// its subtree holds a public specimen; specimens stand
/// under their own kind only, newest first as the public
/// shelf orders them, and show only their cleared
/// photographs, each named by its museum key.
fn museum_view_in(data: &TeddyData, now: u64) -> Value {
    let mut public: Vec<&Specimen> = data
        .specimens
        .iter()
        .filter(|specimen| {
            specimen
                .publications
                .iter()
                .any(|record| record.state == "public")
        })
        .collect();
    public.sort_by_key(|a| std::cmp::Reverse(a.cataloged_at));
    let kinds: Vec<Value> = data
        .kinds
        .iter()
        .filter(|kind| kind.status != "merged")
        .filter_map(|kind| {
            let in_subtree = |specimen: &Specimen| {
                specimen
                    .kind_id
                    .as_deref()
                    .map(|placed| data.is_self_or_descendant(&kind.id, placed))
                    .unwrap_or(false)
            };
            if !public.iter().any(|specimen| in_subtree(specimen)) {
                return None;
            }
            let direct: Vec<&Specimen> = public
                .iter()
                .copied()
                .filter(|specimen| specimen.kind_id.as_deref() == Some(kind.id.as_str()))
                .collect();
            let specimens: Vec<Value> = direct
                .iter()
                .map(|specimen| {
                    let photos: Vec<Value> = TeddyData::photo_paths(specimen)
                        .iter()
                        .filter(|path| {
                            specimen
                                .publications
                                .iter()
                                .any(|record| &record.path == *path && record.state == "public")
                        })
                        .map(|path| Value::String(museum_photo_key(&specimen.owner, path)))
                        .collect();
                    // The made portrait rides beside the
                    // cleared photographs under the same key
                    // law (§2, §6): a specimen stands in the
                    // museum only with a cleared photograph, so
                    // a ready portrait here always stands with
                    // its original in the same breath.
                    let portrait = match (&specimen.portrait_state, &specimen.portrait_path) {
                        (state, Some(path)) if state == "ready" => {
                            Value::String(museum_photo_key(&specimen.owner, path))
                        }
                        _ => Value::Null,
                    };
                    json!({
                        "id": specimen.id,
                        "name": specimen.name,
                        "story": specimen.story,
                        "owner": specimen.owner,
                        "kind_id": specimen.kind_id,
                        "photos": photos,
                        "portrait": portrait,
                    })
                })
                .collect();
            Some(json!({
                "id": kind.id,
                "name": kind.name,
                "line": kind.line,
                "parent_id": kind.parent_id,
                "pile": direct.len(),
                "specimens": specimens,
            }))
        })
        .collect();
    json!({ "kinds": kinds, "grown_at": now })
}

/// One family shelf (§1): a kind with children, and its
/// children standing as shaped holes, each lit or dark for
/// the reader's scope.
pub struct Shelf {
    pub kind: Kind,
    pub holes: Vec<ShelfHole>,
}

/// One shaped hole on a family shelf: a child kind, and
/// whether the reader's scope has placed a thing on it or
/// anywhere beneath it.
pub struct ShelfHole {
    pub kind: Kind,
    pub lit: bool,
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

/// The quest text law (§1): a quest needs its words first,
/// and a quest is a small, kind errand — two hundred letters
/// is plenty. Answers the trimmed words as they will stand.
pub fn valid_quest_text(text: &str) -> AppResult<String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("A quest needs its words first.".to_string());
    }
    if text.chars().count() > QUEST_TEXT_MAX_CHARS {
        return Err("That quest is too long. A quest is a small, kind errand.".to_string());
    }
    Ok(text)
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
    fn sibling_stands(&self, parent_id: Option<&str>, name: &str, exclude: Option<&str>) -> bool {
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
/// A kind page: the kind, its direct count, its children with
/// their counts, and the specimens standing directly under it.
pub type KindPage = (Kind, usize, Vec<(Kind, usize)>, Vec<Specimen>);

/// One quest answer as a view: the specimen id, the specimen's
/// name, and when the answer was given (unix seconds).
pub type QuestAnswerView = (String, String, u64);

/// The quest views answer: the member's standing quests with
/// their answers, and the quests still open to them.
pub type QuestViews = (Vec<(Quest, Option<QuestAnswerView>)>, Vec<Quest>);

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
            let bytes = crate::state_seal::read(&path)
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
        // The same law grows the founding quests (slice 4)
        // into any store that holds none.
        let mut grew = false;
        if data.kinds.is_empty() {
            data.kinds = seed_kinds();
            grew = true;
        }
        if data.quests.is_empty() {
            data.quests = seed_quests();
            grew = true;
        }
        if data.next_quest == 0 {
            data.next_quest = data.quests.len() as u64 + 1;
        }
        if grew {
            store.save(&data)?;
        }
        *store
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())? = data;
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
            portrait_path: None,
            portrait_made_at: None,
            portrait_maker: None,
            portrait_makes: 0,
            portrait_held_reason: String::new(),
            kind_id: kind_id.clone(),
            extra_photos: Vec::new(),
            placement: Vec::new(),
            merged_names: Vec::new(),
            publications: Vec::new(),
        };
        data.specimens.push(specimen.clone());
        if let Some(kind_id) = &kind_id {
            if let Some(kind) = data.kinds.iter_mut().find(|kind| &kind.id == kind_id)
                && kind.first_cataloger.is_none()
            {
                kind.first_cataloger = Some(owner.clone());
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
        shown.sort_by_key(|a| std::cmp::Reverse(a.cataloged_at));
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
    pub fn edit(&self, owner: &str, id: &str, name: &str, story: &str) -> AppResult<Specimen> {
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
    /// the first moment it was queued. Asking from "ready"
    /// queues a re-making (§2: the cataloger may re-make a
    /// portrait they don't like) — the standing portrait stays
    /// on the card until the new one lands. Asking from
    /// "held" asks again, and the house's first look reads
    /// the newest photograph afresh when the hand comes.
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
            specimen.portrait_held_reason = String::new();
        }
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// The portrait hand's work list: every specimen whose ask
    /// stands queued, oldest ask first — the hand works the
    /// queue in the order the asks were made. Each entry is
    /// the specimen as it stands; the road derives the source
    /// photograph from it ([`TeddyStore::portrait_source_path`]).
    pub fn portrait_queue(&self) -> AppResult<Vec<Specimen>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut queued: Vec<Specimen> = data
            .specimens
            .iter()
            .filter(|specimen| specimen.portrait_state == "queued")
            .cloned()
            .collect();
        queued.sort_by_key(|specimen| specimen.portrait_queued_at.unwrap_or(0));
        Ok(queued)
    }

    /// The photograph a portrait is made from: the specimen's
    /// newest — its latest added photograph, or the cataloging
    /// photograph when there is only the one. The thing as it
    /// most recently stands.
    pub fn portrait_source_path(specimen: &Specimen) -> String {
        specimen
            .extra_photos
            .last()
            .map(|photo| photo.path.clone())
            .unwrap_or_else(|| specimen.photo_path.clone())
    }

    /// One queued ask, found for the portrait hand by its
    /// owner's name and the thing's id. A thing not standing
    /// queued — unknown, another member's, already made, or
    /// held — answers the one no-oracle sentence, so the hand
    /// learns nothing about any other collection.
    pub fn portrait_work(&self, owner: &str, id: &str) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        data.specimens
            .iter()
            .find(|specimen| {
                specimen.id == id && specimen.owner == owner && specimen.portrait_state == "queued"
            })
            .cloned()
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())
    }

    /// Hold a queued ask back: the house's first look would
    /// not release the photograph, and its words stand on the
    /// owner's card. Only a queued ask can be held; anything
    /// else answers the no-oracle sentence.
    pub fn hold_portrait(&self, owner: &str, id: &str, reason: &str) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = data
            .specimens
            .iter_mut()
            .find(|specimen| {
                specimen.id == id && specimen.owner == owner && specimen.portrait_state == "queued"
            })
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        specimen.portrait_state = "held".to_string();
        specimen.portrait_held_reason = reason.to_string();
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Land a made portrait on a queued ask: the portrait's
    /// path on the pictures shelf (the road landed the bytes
    /// through the Library's door first), the maker's name as
    /// the hand gave it, and the moment. The record stands
    /// "ready"; the making count rises, so a re-making is
    /// remembered as one. Only a queued ask can be fulfilled;
    /// anything else answers the no-oracle sentence.
    pub fn fulfill_portrait(
        &self,
        owner: &str,
        id: &str,
        portrait_path: &str,
        maker: &str,
        now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = data
            .specimens
            .iter_mut()
            .find(|specimen| {
                specimen.id == id && specimen.owner == owner && specimen.portrait_state == "queued"
            })
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        specimen.portrait_state = "ready".to_string();
        specimen.portrait_path = Some(portrait_path.to_string());
        specimen.portrait_made_at = Some(now);
        specimen.portrait_maker = Some(maker.to_string());
        specimen.portrait_makes += 1;
        specimen.portrait_held_reason = String::new();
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
        // The dropped thing's quest answers go with it
        // (slice 4): no mark stands on a thing that is no
        // longer here.
        data.quest_answers.retain(|answer| answer.specimen_id != id);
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
        let (name, parent_id, line) = data.validate_new_kind(name, parent_id.as_deref(), line)?;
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
        if let Some(kind) = data.kinds.iter_mut().find(|kind| kind.id == kind_id)
            && kind.first_cataloger.is_none()
        {
            kind.first_cataloger = Some(owner);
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
        // Quest answers naming the folded-in thing move to
        // the survivor (slice 4): the mark stands on the
        // thing that carries its photographs now.
        for answer in data.quest_answers.iter_mut() {
            if answer.specimen_id == from_id {
                answer.specimen_id = into_id.to_string();
            }
        }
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
        // The portrait standing rides whole when the survivor
        // carries none of its own: a queued ask with its first
        // moment, a held ask with its words, or a made portrait
        // with its path, moment, maker, and count.
        if survivor.portrait_state == "none" && from.portrait_state != "none" {
            survivor.portrait_state = from.portrait_state.clone();
            survivor.portrait_queued_at = from.portrait_queued_at;
            survivor.portrait_path = from.portrait_path.clone();
            survivor.portrait_made_at = from.portrait_made_at;
            survivor.portrait_maker = from.portrait_maker.clone();
            survivor.portrait_makes = from.portrait_makes;
            survivor.portrait_held_reason = from.portrait_held_reason.clone();
        }
        // The folded-in thing's gate records ride with its
        // photographs (slice 3): a photo that stood public,
        // waiting, or held keeps its standing on the survivor,
        // unless the survivor already carries a record for
        // that same photograph — the survivor's own record
        // stands, as its photographs stood first.
        for record in from.publications.iter() {
            if !survivor
                .publications
                .iter()
                .any(|standing| standing.path == record.path)
            {
                survivor.publications.push(record.clone());
            }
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
        if (new_name.is_some() || new_parent_id.is_some())
            && data.sibling_stands(effective_parent.as_deref(), &effective_name, Some(id))
        {
            return Err("A shelf by that name already stands here.".to_string());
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
        let visible_owner =
            |owner: &str| owner == viewer || circle.iter().any(|name| name == owner);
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
    pub fn kind_page(&self, viewer: &str, circle: &[String], id: &str) -> AppResult<KindPage> {
        let viewer = normalize(viewer);
        let circle: Vec<String> = circle.iter().map(|name| normalize(name)).collect();
        let visible_owner =
            |owner: &str| owner == viewer || circle.iter().any(|name| name == owner);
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
                    specimen.kind_id.as_deref() == Some(kind_id) && visible_owner(&specimen.owner)
                })
                .count()
        };
        let count = count_for(&data, id);
        let children: Vec<(Kind, usize)> = data
            .kinds
            .iter()
            .filter(|child| child.status != "merged" && child.parent_id.as_deref() == Some(id))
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
        specimens.sort_by_key(|a| std::cmp::Reverse(a.cataloged_at));
        Ok((kind, count, children, specimens))
    }

    // ---- The public gate (slice 3, §4) ----

    /// One specimen by its id, whoever owns it — the gate
    /// roads' way of learning whose thing stands here before
    /// they decide whose hand may act. The roads answer the
    /// no-oracle sentence themselves when the hand is wrong.
    pub fn specimen_by_id(&self, id: &str) -> Option<Specimen> {
        let data = self.inner.lock().ok()?;
        data.specimens
            .iter()
            .find(|specimen| specimen.id == id)
            .cloned()
    }

    /// A specimen as the public shelf shows it: only its
    /// cleared photographs stand.
    pub fn public_specimen_json(&self, specimen: &Specimen) -> Value {
        match self.inner.lock() {
            Ok(data) => public_specimen_json_in(&data, specimen),
            Err(_) => public_specimen_json_in(&TeddyData::default(), specimen),
        }
    }

    /// The public shelf: every specimen carrying at least one
    /// cleared photograph, newest first, each shown by
    /// [`Self::public_specimen_json`]'s rule — only cleared
    /// photographs stand in the answer.
    pub fn public_shelf(&self) -> AppResult<Vec<Specimen>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut shown: Vec<Specimen> = data
            .specimens
            .iter()
            .filter(|specimen| {
                specimen
                    .publications
                    .iter()
                    .any(|record| record.state == "public")
            })
            .cloned()
            .collect();
        shown.sort_by_key(|a| std::cmp::Reverse(a.cataloged_at));
        Ok(shown)
    }

    /// Begin an ask (§4.2): the photograph stands waiting
    /// before the Table, with the asker and the house first
    /// look's flags on its record. The road opens the photo
    /// case next and stamps its number with
    /// [`Self::stamp_case`]; if the case cannot open, the road
    /// undoes this with [`Self::cancel_ask`]. Refusals, in
    /// plain words: the photo is not this thing's, the photo
    /// already waits on an open case, or the photo already
    /// stands public. A held photo may be asked again — the
    /// retake road is a new ask, and it is unlimited (§4.2.3).
    pub fn begin_ask(
        &self,
        owner: &str,
        asker: &str,
        id: &str,
        photo_path: &str,
        flags: Vec<String>,
        now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let asker = normalize(asker);
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        if !TeddyData::photo_paths(specimen)
            .iter()
            .any(|path| path == &photo_path)
        {
            return Err("That photo does not stand with this thing.".to_string());
        }
        if let Some(record) = specimen
            .publications
            .iter()
            .find(|record| record.path == photo_path)
        {
            match record.state.as_str() {
                "waiting" => {
                    return Err("That photo already waits before the Round Table.".to_string());
                }
                "public" => {
                    return Err("That photo already stands on the public shelf.".to_string());
                }
                _ => {}
            }
        }
        let record = match specimen
            .publications
            .iter_mut()
            .find(|record| record.path == photo_path)
        {
            Some(record) => record,
            None => {
                specimen.publications.push(Publication::fresh(&photo_path));
                specimen
                    .publications
                    .iter_mut()
                    .find(|record| record.path == photo_path)
                    .expect("the record stands")
            }
        };
        record.state = "waiting".to_string();
        record.asked_by = Some(asker);
        record.asked_at = Some(now);
        record.case_id = None;
        record.decided_by = None;
        record.decided_at = None;
        record.reason = String::new();
        record.flags = flags;
        record.flagged_by = None;
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Stamp the Table case's number onto a waiting (or
    /// Hunt-held) gate record — the second step of the ask
    /// and of a flag-down, once the case stands open.
    pub fn stamp_case(
        &self,
        owner: &str,
        id: &str,
        photo_path: &str,
        case_id: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        let record = specimen
            .publications
            .iter_mut()
            .find(|record| record.path == photo_path)
            .ok_or_else(|| "That photo does not stand with this thing.".to_string())?;
        record.case_id = Some(case_id);
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Undo a begun ask whose case could not open: the photo
    /// stands private again, as if the ask had never been
    /// spoken. Only a record still waiting, with no case
    /// stamped, can be undone this way.
    pub fn cancel_ask(&self, owner: &str, id: &str, photo_path: &str) -> AppResult<()> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        if let Some(record) = specimen
            .publications
            .iter_mut()
            .find(|record| record.path == photo_path)
            && record.state == "waiting"
            && record.case_id.is_none()
        {
            record.state = "private".to_string();
            record.asked_by = None;
            record.asked_at = None;
            record.flags = Vec::new();
        }
        self.save(&data)
    }

    /// Carry out the Table's verdict on a photo case (§4.2):
    /// Keep sets the photo on the public shelf; Remove holds
    /// it back, with the deciding voter's written reason
    /// standing as the soft words. The verdict lands only on
    /// the record that still waits on THAT case — a photo
    /// narrowed back to private has cleared its case number,
    /// so a late verdict changes nothing and answers `None`.
    /// A Hunt photo record stands private with its case
    /// number standing, and the same rule judges it: Keep
    /// restores it to the public shelf, Remove holds it.
    pub fn apply_verdict(
        &self,
        case_id: u64,
        keep: bool,
        decided_by: &str,
        reason: &str,
        now: u64,
    ) -> AppResult<Option<Specimen>> {
        let decided_by = normalize(decided_by);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut found: Option<Specimen> = None;
        for specimen in data.specimens.iter_mut() {
            let Some(record) = specimen
                .publications
                .iter_mut()
                .find(|record| record.case_id == Some(case_id))
            else {
                continue;
            };
            if record.state != "waiting" && record.state != "private" {
                continue;
            }
            if keep {
                record.state = "public".to_string();
                record.reason = String::new();
            } else {
                record.state = "held".to_string();
                record.reason = reason.to_string();
            }
            record.decided_by = Some(decided_by.clone());
            record.decided_at = Some(now);
            found = Some(specimen.clone());
            break;
        }
        if found.is_some() {
            self.save(&data)?;
        }
        Ok(found)
    }

    /// A member's flag takes a public photo down at once
    /// (§4.2.4): it leaves the public shelf in this act, and
    /// stands waiting on the fresh case the road opens next
    /// (stamped with [`Self::stamp_case`]) — or, on the
    /// Hunt's lane (`hunt`), it stands private with the Hunt
    /// case's number to be stamped on it, judged by the same
    /// verdict rule. Only a public photo can be flagged down.
    pub fn flag_down(
        &self,
        flagged_by: &str,
        id: &str,
        photo_path: &str,
        hunt: bool,
        _now: u64,
    ) -> AppResult<Specimen> {
        let flagged_by = normalize(flagged_by);
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = data
            .specimens
            .iter_mut()
            .find(|specimen| specimen.id == id)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        let record = specimen
            .publications
            .iter_mut()
            .find(|record| record.path == photo_path)
            .filter(|record| record.state == "public")
            .ok_or_else(|| "That photo does not stand on the public shelf.".to_string())?;
        record.state = if hunt {
            "private".to_string()
        } else {
            "waiting".to_string()
        };
        record.case_id = None;
        record.flagged_by = Some(flagged_by);
        record.decided_by = None;
        record.decided_at = None;
        record.reason = String::new();
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Narrow a photo back to private (§5): the owner or the
    /// linked parent, at any moment, instantly — no case, no
    /// permission, no waiting. The record's case number is
    /// cleared, so a verdict spoken later on that case finds
    /// nothing waiting and changes nothing.
    pub fn narrow(&self, owner: &str, id: &str, photo_path: &str) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        if !TeddyData::photo_paths(specimen)
            .iter()
            .any(|path| path == &photo_path)
        {
            return Err("That photo does not stand with this thing.".to_string());
        }
        let record = match specimen
            .publications
            .iter_mut()
            .find(|record| record.path == photo_path)
        {
            Some(record) => record,
            None => {
                return Err("That photo already stands private.".to_string());
            }
        };
        if record.state == "private" && record.case_id.is_none() {
            return Err("That photo already stands private.".to_string());
        }
        record.state = "private".to_string();
        record.case_id = None;
        record.flagged_by = None;
        record.reason = String::new();
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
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
        proposed.sort_by_key(|a| a.0.created_at);
        Ok(proposed)
    }

    // ---- The game layer (slice 4, §1, §5, §6) ----

    /// Every quest standing for this member — offered to the
    /// whole house, or to them in particular — each with the
    /// member's own answer standing on it when they have
    /// answered: the answering specimen's id and name, and
    /// when. And every quest this member has offered, in the
    /// order they offered them. No one else's answers are
    /// counted or shown anywhere (§1).
    pub fn quest_views(&self, member: &str) -> AppResult<QuestViews> {
        let member = normalize(member);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let answer_for = |quest_id: &str| {
            data.quest_answers
                .iter()
                .find(|answer| answer.quest_id == quest_id && answer.member == member)
                .map(|answer| {
                    let name = data
                        .specimens
                        .iter()
                        .find(|specimen| specimen.id == answer.specimen_id)
                        .map(|specimen| specimen.name.clone())
                        .unwrap_or_default();
                    (answer.specimen_id.clone(), name, answer.at)
                })
        };
        let standing: Vec<(Quest, Option<QuestAnswerView>)> = data
            .quests
            .iter()
            .filter(|quest| {
                quest.offered_to.is_none() || quest.offered_to.as_deref() == Some(member.as_str())
            })
            .map(|quest| (quest.clone(), answer_for(&quest.id)))
            .collect();
        let offered: Vec<Quest> = data
            .quests
            .iter()
            .filter(|quest| quest.offered_by.as_deref() == Some(member.as_str()))
            .cloned()
            .collect();
        Ok((standing, offered))
    }

    /// Offer a gentle quest (§1): to one member, or to the
    /// whole house when it names no one. The words are lawed
    /// here; that the named member stands in the house, and
    /// that a child's quests come from their family, are the
    /// road's checks, made against the accounts store before
    /// this is called.
    pub fn offer_quest(
        &self,
        offered_by: &str,
        text: &str,
        offered_to: Option<String>,
        now: u64,
    ) -> AppResult<Quest> {
        let offered_by = normalize(offered_by);
        let text = valid_quest_text(text)?;
        let offered_to = offered_to.map(|name| normalize(&name));
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let quest = Quest {
            id: format!("quest:{}", data.next_quest),
            text,
            offered_by: Some(offered_by),
            offered_to,
            created_at: now,
        };
        data.next_quest += 1;
        data.quests.push(quest.clone());
        self.save(&data)?;
        Ok(quest)
    }

    /// Answer a quest with one of the member's own things
    /// (§1): the thing's card carries the quest's mark from
    /// here on. An unknown quest, a quest that does not stand
    /// for this member, and a thing that is not theirs all
    /// answer the one no-oracle sentence. A quest answered
    /// already refuses in plain words, naming the thing that
    /// carries its mark.
    pub fn answer_quest(
        &self,
        member: &str,
        quest_id: &str,
        specimen_id: &str,
        now: u64,
    ) -> AppResult<(Specimen, Quest)> {
        let member = normalize(member);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let quest = data
            .quests
            .iter()
            .find(|quest| quest.id == quest_id)
            .filter(|quest| {
                quest.offered_to.is_none() || quest.offered_to.as_deref() == Some(member.as_str())
            })
            .cloned()
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        let specimen = data
            .specimens
            .iter()
            .find(|specimen| specimen.id == specimen_id && specimen.owner == member)
            .cloned()
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())?;
        if let Some(answer) = data
            .quest_answers
            .iter()
            .find(|answer| answer.quest_id == quest_id && answer.member == member)
        {
            let standing = data
                .specimens
                .iter()
                .find(|held| held.id == answer.specimen_id)
                .map(|held| held.name.clone())
                .unwrap_or_default();
            return Err(format!(
                "You have answered this quest — {standing} carries its mark."
            ));
        }
        data.quest_answers.push(QuestAnswer {
            quest_id: quest_id.to_string(),
            member,
            specimen_id: specimen_id.to_string(),
            at: now,
        });
        self.save(&data)?;
        Ok((specimen, quest))
    }

    /// Family shelves with shaped holes (§1): every standing
    /// kind that has a standing child, in the tree's order,
    /// its children standing as holes. A hole is lit for a
    /// scope when the scope's specimens include one placed on
    /// that kind or anywhere beneath it. Two scopes answer at
    /// once: the member's own things, and the family's.
    pub fn shelves(
        &self,
        mine: &[String],
        family: &[String],
    ) -> AppResult<(Vec<Shelf>, Vec<Shelf>)> {
        let mine: Vec<String> = mine.iter().map(|name| normalize(name)).collect();
        let family: Vec<String> = family.iter().map(|name| normalize(name)).collect();
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let build = |owners: &[String]| -> Vec<Shelf> {
            data.kinds
                .iter()
                .filter(|kind| kind.status != "merged")
                .filter_map(|kind| {
                    let holes: Vec<ShelfHole> = data
                        .kinds
                        .iter()
                        .filter(|child| {
                            child.status != "merged"
                                && child.parent_id.as_deref() == Some(kind.id.as_str())
                        })
                        .map(|child| {
                            let lit = data.specimens.iter().any(|specimen| {
                                owners.iter().any(|owner| owner == &specimen.owner)
                                    && specimen
                                        .kind_id
                                        .as_deref()
                                        .map(|placed| data.is_self_or_descendant(&child.id, placed))
                                        .unwrap_or(false)
                            });
                            ShelfHole {
                                kind: child.clone(),
                                lit,
                            }
                        })
                        .collect();
                    if holes.is_empty() {
                        None
                    } else {
                        Some(Shelf {
                            kind: kind.clone(),
                            holes,
                        })
                    }
                })
                .collect()
        };
        Ok((build(&mine), build(&family)))
    }

    /// The pile on a kind page (§5): how many public
    /// specimens — the public shelf's set, the specimens
    /// carrying a cleared photograph — stand placed directly
    /// on this kind. A fact about the catalog's fullness,
    /// never a score beside a name.
    pub fn public_pile(&self, kind_id: &str) -> usize {
        match self.inner.lock() {
            Ok(data) => data
                .specimens
                .iter()
                .filter(|specimen| {
                    specimen.kind_id.as_deref() == Some(kind_id)
                        && specimen
                            .publications
                            .iter()
                            .any(|record| record.state == "public")
                })
                .count(),
            Err(_) => 0,
        }
    }

    /// The museum view (§6): the public catalog as the porch
    /// shows it — see [`museum_view_in`].
    pub fn museum_view(&self, now: u64) -> Value {
        match self.inner.lock() {
            Ok(data) => museum_view_in(&data, now),
            Err(_) => json!({ "kinds": [], "grown_at": now }),
        }
    }

    /// Every cleared photograph in the museum, as the push
    /// needs it: its museum key, its owner, and its path on
    /// the pictures shelf, so the road can fetch the bytes.
    pub fn museum_photo_refs(&self) -> Vec<(String, String, String)> {
        let data = match self.inner.lock() {
            Ok(data) => data,
            Err(_) => return Vec::new(),
        };
        let mut refs = Vec::new();
        for specimen in data.specimens.iter() {
            for path in TeddyData::photo_paths(specimen) {
                if specimen
                    .publications
                    .iter()
                    .any(|record| record.path == path && record.state == "public")
                {
                    refs.push((
                        museum_photo_key(&specimen.owner, &path),
                        specimen.owner.clone(),
                        path,
                    ));
                }
            }
            // The made portrait rides the same push (§2, §6),
            // under the same key law, when the specimen stands
            // in the museum at all — which is to say, when one
            // of its own photographs stands cleared beside it.
            if specimen.portrait_state == "ready"
                && let Some(portrait_path) = &specimen.portrait_path
                && specimen
                    .publications
                    .iter()
                    .any(|record| record.state == "public")
            {
                refs.push((
                    museum_photo_key(&specimen.owner, portrait_path),
                    specimen.owner.clone(),
                    portrait_path.clone(),
                ));
            }
        }
        refs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, TeddyStore) {
        let dir = tempdir().expect("tempdir");
        let store = TeddyStore::load_from_path(dir.path().join("teddy.json")).expect("teddy store");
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
                .catalog(
                    "scarlett",
                    "a.jpg",
                    "   ",
                    "story",
                    CatalogPlacement::None,
                    1
                )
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
            .catalog(
                "scarlett",
                "a.jpg",
                &at_cap,
                "story",
                CatalogPlacement::None,
                1,
            )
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
            .catalog(
                "scarlett",
                "a.jpg",
                "First",
                "s",
                CatalogPlacement::None,
                100,
            )
            .expect("catalog");
        store
            .catalog(
                "maxwell",
                "b.jpg",
                "Second",
                "s",
                CatalogPlacement::None,
                200,
            )
            .expect("catalog");
        store
            .catalog(
                "stranger",
                "c.jpg",
                "Hidden",
                "s",
                CatalogPlacement::None,
                300,
            )
            .expect("catalog");
        store
            .catalog(
                "scarlett",
                "d.jpg",
                "Third",
                "s",
                CatalogPlacement::None,
                400,
            )
            .expect("catalog");
        let circle = vec!["maxwell".to_string()];
        let shown = store.visible("scarlett", &circle).expect("visible");
        let names: Vec<&str> = shown
            .iter()
            .map(|specimen| specimen.name.as_str())
            .collect();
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
            .catalog(
                "scarlett",
                "a.jpg",
                "Sir Buttons",
                "s",
                CatalogPlacement::None,
                1,
            )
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
    fn a_made_portrait_stands_ready_with_its_maker_and_its_label() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Sir Buttons",
                "s",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        store
            .queue_portrait("scarlett", &specimen.id, 500)
            .expect("queue");
        // The hand's work list carries the ask, and the work
        // lookup finds it by owner and id.
        let queue = store.portrait_queue().expect("queue list");
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].id, specimen.id);
        let work = store
            .portrait_work("scarlett", &specimen.id)
            .expect("work stands");
        assert_eq!(TeddyStore::portrait_source_path(&work), "a.jpg");
        let made = store
            .fulfill_portrait(
                "scarlett",
                &specimen.id,
                "Portraits/portrait-a.png",
                "the portrait hand",
                900,
            )
            .expect("fulfill");
        assert_eq!(made.portrait_state, "ready");
        assert_eq!(
            made.portrait_path.as_deref(),
            Some("Portraits/portrait-a.png")
        );
        assert_eq!(made.portrait_made_at, Some(900));
        assert_eq!(made.portrait_maker.as_deref(), Some("the portrait hand"));
        assert_eq!(made.portrait_makes, 1);
        // The card carries the whole standing, under the plain
        // words that keep the art from ever posing as the truth.
        let shown = store.specimen_json(&made);
        assert_eq!(shown["portrait"]["state"], "ready");
        assert_eq!(shown["portrait"]["path"], "Portraits/portrait-a.png");
        assert_eq!(shown["portrait"]["label"], "generated portrait");
        assert_eq!(shown["portrait"]["held_reason"], "");
        // And the queue is empty again.
        assert!(store.portrait_queue().expect("queue list").is_empty());
    }

    #[test]
    fn portrait_work_hold_and_fulfill_refuse_anything_not_queued() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Sir Buttons",
                "s",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        // Never asked: no work, no hold, no fulfill.
        assert_eq!(
            store
                .portrait_work("scarlett", &specimen.id)
                .expect_err("no work"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .hold_portrait("scarlett", &specimen.id, "words")
                .expect_err("no hold"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .fulfill_portrait("scarlett", &specimen.id, "Portraits/p.png", "hand", 5)
                .expect_err("no fulfill"),
            NO_SUCH_SPECIMEN
        );
        // Queued, but under another name the hand learns nothing.
        store
            .queue_portrait("scarlett", &specimen.id, 500)
            .expect("queue");
        assert_eq!(
            store
                .portrait_work("maxwell", &specimen.id)
                .expect_err("not yours"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .fulfill_portrait("maxwell", &specimen.id, "Portraits/p.png", "hand", 5)
                .expect_err("not yours"),
            NO_SUCH_SPECIMEN
        );
    }

    #[test]
    fn a_held_ask_carries_its_words_and_may_be_asked_again() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Sir Buttons",
                "s",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        store
            .queue_portrait("scarlett", &specimen.id, 500)
            .expect("queue");
        let held = store
            .hold_portrait(
                "scarlett",
                &specimen.id,
                "A person may be in this photograph.",
            )
            .expect("hold");
        assert_eq!(held.portrait_state, "held");
        let shown = store.specimen_json(&held);
        assert_eq!(
            shown["portrait"]["held_reason"],
            "A person may be in this photograph."
        );
        // A held ask is not work, and cannot be fulfilled.
        assert!(store.portrait_queue().expect("queue list").is_empty());
        assert_eq!(
            store
                .fulfill_portrait("scarlett", &specimen.id, "Portraits/p.png", "hand", 5)
                .expect_err("held is not fulfillable"),
            NO_SUCH_SPECIMEN
        );
        // Asking again clears the words and queues afresh.
        let again = store
            .queue_portrait("scarlett", &specimen.id, 900)
            .expect("ask again");
        assert_eq!(again.portrait_state, "queued");
        assert_eq!(again.portrait_queued_at, Some(900));
        assert_eq!(again.portrait_held_reason, "");
    }

    #[test]
    fn asking_from_ready_queues_a_remaking_and_the_old_portrait_stands() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Sir Buttons",
                "s",
                CatalogPlacement::None,
                1,
            )
            .expect("catalog");
        store
            .queue_portrait("scarlett", &specimen.id, 100)
            .expect("queue");
        store
            .fulfill_portrait("scarlett", &specimen.id, "Portraits/one.png", "hand", 200)
            .expect("fulfill");
        let requeued = store
            .queue_portrait("scarlett", &specimen.id, 300)
            .expect("re-queue");
        assert_eq!(requeued.portrait_state, "queued");
        assert_eq!(requeued.portrait_queued_at, Some(300));
        // The first making stands on the card until the new
        // one lands.
        let shown = store.specimen_json(&requeued);
        assert_eq!(shown["portrait"]["path"], "Portraits/one.png");
        assert_eq!(shown["portrait"]["makes"], 1);
        let remade = store
            .fulfill_portrait("scarlett", &specimen.id, "Portraits/two.png", "hand", 400)
            .expect("fulfill the remaking");
        assert_eq!(remade.portrait_state, "ready");
        assert_eq!(remade.portrait_path.as_deref(), Some("Portraits/two.png"));
        assert_eq!(remade.portrait_made_at, Some(400));
        assert_eq!(remade.portrait_makes, 2);
    }

    #[test]
    fn the_portrait_queue_works_oldest_ask_first_and_reads_the_newest_photo() {
        let (_dir, store) = store();
        let first = store
            .catalog("scarlett", "one.jpg", "One", "s", CatalogPlacement::None, 1)
            .expect("catalog one");
        let second = store
            .catalog("scarlett", "two.jpg", "Two", "s", CatalogPlacement::None, 2)
            .expect("catalog two");
        store
            .add_photo("scarlett", &second.id, "two-later.jpg", 50)
            .expect("add photo");
        store
            .queue_portrait("scarlett", &second.id, 900)
            .expect("queue second");
        store
            .queue_portrait("scarlett", &first.id, 700)
            .expect("queue first");
        let queue = store.portrait_queue().expect("queue list");
        assert_eq!(queue.len(), 2);
        assert_eq!(queue[0].id, first.id);
        assert_eq!(queue[1].id, second.id);
        // The source is the newest photograph of the thing.
        assert_eq!(TeddyStore::portrait_source_path(&queue[1]), "two-later.jpg");
        assert_eq!(TeddyStore::portrait_source_path(&queue[0]), "one.jpg");
    }

    #[test]
    fn the_portrait_is_public_only_beside_a_cleared_photograph() {
        let (_dir, store) = store();
        let bear = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::Under("kind:brown-bear-stuffy".to_string()),
                100,
            )
            .expect("catalog");
        store
            .queue_portrait("scarlett", &bear.id, 110)
            .expect("queue");
        store
            .fulfill_portrait("scarlett", &bear.id, "Portraits/barnaby.png", "hand", 120)
            .expect("fulfill");
        // Nothing cleared: the public answer names no portrait.
        let public = store.public_specimen_json(
            &store
                .visible("scarlett", &[])
                .expect("visible")
                .into_iter()
                .next()
                .expect("the bear"),
        );
        assert_eq!(public["portrait"]["path"], Value::Null);
        // Clear the photograph at the gate, and the portrait
        // stands beside it in the public answer and the museum.
        store
            .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 200)
            .expect("ask");
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 61)
            .expect("stamp");
        store
            .apply_verdict(61, true, "maxwell", "", 201)
            .expect("verdict");
        let public = store.public_specimen_json(
            &store
                .visible("scarlett", &[])
                .expect("visible")
                .into_iter()
                .next()
                .expect("the bear"),
        );
        assert_eq!(public["portrait"]["path"], "Portraits/barnaby.png");
        let museum = store.museum_view(999);
        let kinds = museum["kinds"].as_array().expect("kinds");
        let shelf = kinds
            .iter()
            .find(|kind| kind["id"] == "kind:brown-bear-stuffy")
            .expect("the shelf stands");
        let shown = &shelf["specimens"][0];
        assert_eq!(
            shown["portrait"],
            museum_photo_key("scarlett", "Portraits/barnaby.png")
        );
        // The portrait's bytes ride the push under that key.
        let refs = store.museum_photo_refs();
        assert!(refs.iter().any(|(key, owner, path)| {
            key == &museum_photo_key("scarlett", "Portraits/barnaby.png")
                && owner == "scarlett"
                && path == "Portraits/barnaby.png"
        }));
    }

    #[test]
    fn drop_removes_only_that_record() {
        let (_dir, store) = store();
        let first = store
            .catalog("scarlett", "a.jpg", "First", "s", CatalogPlacement::None, 1)
            .expect("catalog");
        store
            .catalog(
                "scarlett",
                "b.jpg",
                "Second",
                "s",
                CatalogPlacement::None,
                2,
            )
            .expect("catalog");
        store
            .catalog(
                "maxwell",
                "a.jpg",
                "Not Hers",
                "s",
                CatalogPlacement::None,
                3,
            )
            .expect("catalog");
        // Another member cannot drop it, and an unknown id is
        // the same sentence.
        assert_eq!(
            store.drop("maxwell", &first.id).expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .drop("scarlett", "no-such-id")
                .expect_err("must refuse"),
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
                .confirm_kind("maxwell", &other.id, Some("Bears".to_string()), None, 100,)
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
            .propose_kind("scarlett", "Capybaras", Some(kind.id.clone()), "line", 2)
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
        assert_eq!(
            moved.from_kind_id.as_deref(),
            Some("kind:brown-bear-stuffy")
        );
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
        assert!(
            tree.iter()
                .all(|(kind, _)| kind.id != "kind:brown-bear-stuffy")
        );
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
            .catalog(
                "scarlett",
                "a.jpg",
                "Loose",
                "s",
                CatalogPlacement::None,
                10,
            )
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
            .catalog(
                "scarlett",
                "a.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::None,
                100,
            )
            .expect("catalog");
        let other = store
            .catalog(
                "scarlett",
                "b.jpg",
                "Other",
                "s",
                CatalogPlacement::None,
                110,
            )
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
            .catalog(
                "scarlett",
                "young.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::None,
                100,
            )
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
    fn the_gate_walks_ask_verdict_narrow_flag_and_reask() {
        let (_dir, store) = store();
        let bear = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::None,
                100,
            )
            .expect("catalog");
        store
            .add_photo("scarlett", &bear.id, "bear2.jpg", 110)
            .expect("add photo");
        // A photo that is not the thing's refuses in its words.
        assert_eq!(
            store
                .begin_ask("scarlett", "scarlett", &bear.id, "nope.jpg", vec![], 120)
                .expect_err("must refuse"),
            "That photo does not stand with this thing."
        );
        // The ask stands waiting, with the asker and the flags.
        let asked = store
            .begin_ask(
                "scarlett",
                "knight",
                &bear.id,
                "bear.jpg",
                vec!["A person may be in this photo.".to_string()],
                120,
            )
            .expect("ask");
        let record = &asked.publications[0];
        assert_eq!(record.state, "waiting");
        assert_eq!(record.asked_by.as_deref(), Some("knight"));
        assert_eq!(record.flags.len(), 1);
        // A second ask while it waits refuses.
        assert_eq!(
            store
                .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 121)
                .expect_err("must refuse"),
            "That photo already waits before the Round Table."
        );
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 7)
            .expect("stamp");
        // A verdict for another case changes nothing.
        assert!(
            store
                .apply_verdict(99, true, "dame", "fine", 130)
                .expect("verdict")
                .is_none()
        );
        // Narrowing clears the case: the late verdict lands nowhere.
        let narrowed = store
            .narrow("scarlett", &bear.id, "bear.jpg")
            .expect("narrow");
        assert_eq!(narrowed.publications[0].state, "private");
        assert_eq!(narrowed.publications[0].case_id, None);
        assert!(
            store
                .apply_verdict(7, true, "dame", "fine", 131)
                .expect("late verdict")
                .is_none()
        );
        // Narrowing a private photo refuses in its words.
        assert_eq!(
            store
                .narrow("scarlett", &bear.id, "bear.jpg")
                .expect_err("must refuse"),
            "That photo already stands private."
        );
        // Ask again; the Table says no, with its reason standing.
        store
            .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 140)
            .expect("re-ask");
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 8)
            .expect("stamp");
        let held = store
            .apply_verdict(8, false, "dame", "A person can be seen in this photo.", 150)
            .expect("verdict")
            .expect("the record stands");
        assert_eq!(held.publications[0].state, "held");
        assert_eq!(
            held.publications[0].reason,
            "A person can be seen in this photo."
        );
        assert_eq!(held.publications[0].decided_by.as_deref(), Some("dame"));
        // A held photo may be asked again (the retake road).
        store
            .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 160)
            .expect("ask after held");
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 9)
            .expect("stamp");
        let public = store
            .apply_verdict(9, true, "knight", "Only the bear.", 170)
            .expect("verdict")
            .expect("the record stands");
        assert_eq!(public.publications[0].state, "public");
        // Asking a public photo refuses; the public shelf shows
        // only the cleared photograph.
        assert_eq!(
            store
                .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 171)
                .expect_err("must refuse"),
            "That photo already stands on the public shelf."
        );
        let shelf = store.public_shelf().expect("shelf");
        assert_eq!(shelf.len(), 1);
        let shown = store.public_specimen_json(&shelf[0]);
        let photos = shown["photos"].as_array().expect("photos");
        assert_eq!(photos.len(), 1);
        assert_eq!(photos[0]["path"], "bear.jpg");
        // A flag takes it down at once, into a fresh case.
        let flagged = store
            .flag_down("maxwell", &bear.id, "bear.jpg", false, 180)
            .expect("flag down");
        assert_eq!(flagged.publications[0].state, "waiting");
        assert_eq!(
            flagged.publications[0].flagged_by.as_deref(),
            Some("maxwell")
        );
        assert!(store.public_shelf().expect("shelf").is_empty());
        // A photo that does not stand public cannot be flagged.
        assert_eq!(
            store
                .flag_down("maxwell", &bear.id, "bear.jpg", false, 181)
                .expect_err("must refuse"),
            "That photo does not stand on the public shelf."
        );
        // The Hunt lane: the record stands private, its case
        // number stamped, and the Hunt's verdict judges it.
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 10)
            .expect("stamp");
        let restored = store
            .apply_verdict(10, true, "dame", "reviewed", 190)
            .expect("verdict")
            .expect("the record stands");
        assert_eq!(restored.publications[0].state, "public");
        let hunted = store
            .flag_down("maxwell", &bear.id, "bear.jpg", true, 200)
            .expect("hunt flag down");
        assert_eq!(hunted.publications[0].state, "private");
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 11)
            .expect("stamp");
        let held = store
            .apply_verdict(11, false, "dame", "house words", 210)
            .expect("verdict")
            .expect("the record stands");
        assert_eq!(held.publications[0].state, "held");
    }

    #[test]
    fn gate_records_ride_a_merge_and_die_with_a_drop() {
        let (_dir, store) = store();
        let young = store
            .catalog(
                "scarlett",
                "young.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::None,
                100,
            )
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
            .begin_ask("scarlett", "scarlett", &older.id, "older.jpg", vec![], 210)
            .expect("ask");
        store
            .stamp_case("scarlett", &older.id, "older.jpg", 3)
            .expect("stamp");
        store
            .apply_verdict(3, true, "dame", "Only the bear.", 220)
            .expect("verdict");
        let survivor = store
            .merge_specimens("scarlett", &older.id, &young.id, 300)
            .expect("merge");
        // The public standing rode with the photograph.
        assert!(
            survivor
                .publications
                .iter()
                .any(|record| record.path == "older.jpg" && record.state == "public")
        );
        let shelf = store.public_shelf().expect("shelf");
        assert_eq!(shelf.len(), 1);
        assert_eq!(shelf[0].id, young.id);
        // Dropping the survivor takes its gate records with it.
        store.drop("scarlett", &young.id).expect("drop");
        assert!(store.public_shelf().expect("shelf").is_empty());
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
    // ---- Slice 4: the game layer (§1, §5, §6) ----

    #[test]
    fn the_founding_quests_stand_verbatim() {
        let (_dir, store) = store();
        let (standing, offered) = store.quest_views("scarlett").expect("quests");
        assert!(offered.is_empty());
        let texts: Vec<&str> = standing
            .iter()
            .map(|(quest, _)| quest.text.as_str())
            .collect();
        assert_eq!(
            texts,
            vec![
                "Find something older than you.",
                "Find a red thing that rolls.",
                "Find a thing that was a gift.",
                "Find the softest thing in your house.",
            ]
        );
        for (index, (quest, answer)) in standing.iter().enumerate() {
            assert_eq!(quest.id, format!("quest:{}", index + 1));
            assert_eq!(quest.offered_by, None);
            assert_eq!(quest.offered_to, None);
            assert_eq!(quest.created_at, 0);
            assert!(answer.is_none());
        }
        // The founding set stands for every member.
        let (standing, _) = store.quest_views("maxwell").expect("quests");
        assert_eq!(standing.len(), 4);
    }

    #[test]
    fn a_slice_three_file_loads_and_grows_the_founding_quests() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("teddy.json");
        // A slice-3-shaped record: kinds stand (so no seed
        // tree grows), a specimen carries a gate record, and
        // there are no quest fields anywhere.
        std::fs::write(
            &path,
            r#"{"specimens":[{"id":"s1","owner":"scarlett","photo_path":"old.jpg","name":"Old Bear","story":"from before","cataloged_at":42,"portrait_state":"none","publications":[{"path":"old.jpg","state":"public","asked_by":"maxwell","case_id":7}]}],"kinds":[{"id":"kind:bears","name":"Bears","parent_id":null,"line":"Every kind of stuffed bear.","status":"confirmed","created_at":0}],"keepers":[]}"#,
        )
        .expect("write slice-3 file");
        let store = TeddyStore::load_from_path(path).expect("load");
        let (standing, _) = store.quest_views("scarlett").expect("quests");
        assert_eq!(standing.len(), 4);
        assert_eq!(standing[0].0.text, "Find something older than you.");
        // The slice-3 record stands untouched beside them.
        let visible = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].publications.len(), 1);
        assert_eq!(visible[0].publications[0].state, "public");
        // And the first offered quest takes the next number.
        let quest = store
            .offer_quest("scarlett", "Find a shiny thing.", None, 100)
            .expect("offer");
        assert_eq!(quest.id, "quest:5");
    }

    #[test]
    fn offer_and_answer_quest_rules() {
        let (_dir, store) = store();
        // The words are lawed: nothing, and too much.
        assert_eq!(
            store
                .offer_quest("maxwell", "   ", None, 1)
                .expect_err("must refuse"),
            "A quest needs its words first."
        );
        let long = "q".repeat(QUEST_TEXT_MAX_CHARS + 1);
        assert_eq!(
            store
                .offer_quest("maxwell", &long, None, 1)
                .expect_err("must refuse"),
            "That quest is too long. A quest is a small, kind errand."
        );
        // An open quest and one offered to a single member.
        let open = store
            .offer_quest("maxwell", "  Find a thing with stripes.  ", None, 10)
            .expect("offer open");
        assert_eq!(open.id, "quest:5");
        assert_eq!(open.text, "Find a thing with stripes.");
        assert_eq!(open.offered_by.as_deref(), Some("maxwell"));
        assert_eq!(open.offered_to, None);
        let directed = store
            .offer_quest(
                "maxwell",
                "Find your oldest sock.",
                Some("Scarlett".to_string()),
                11,
            )
            .expect("offer directed");
        assert_eq!(directed.offered_to.as_deref(), Some("scarlett"));

        // Standing: the directed quest stands for scarlett
        // alone; the open one stands for everyone; the
        // offerer's own list carries both.
        let (standing, _) = store.quest_views("stranger").expect("quests");
        assert!(standing.iter().all(|(quest, _)| quest.id != directed.id));
        assert!(standing.iter().any(|(quest, _)| quest.id == open.id));
        let (standing, offered) = store.quest_views("maxwell").expect("quests");
        assert!(standing.iter().all(|(quest, _)| quest.id != directed.id));
        assert_eq!(offered.len(), 2);
        let (standing, _) = store.quest_views("scarlett").expect("quests");
        assert!(standing.iter().any(|(quest, _)| quest.id == directed.id));

        // Answering: scarlett answers the directed quest with
        // her own thing, and the mark stands on its card.
        let bear = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::None,
                20,
            )
            .expect("catalog");
        let (answered, quest) = store
            .answer_quest("scarlett", &directed.id, &bear.id, 30)
            .expect("answer");
        assert_eq!(answered.id, bear.id);
        assert_eq!(quest.id, directed.id);
        let shown = store.specimen_json(&answered);
        let marks = shown["quests"].as_array().expect("marks");
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0]["id"], directed.id.as_str());
        assert_eq!(marks[0]["text"], "Find your oldest sock.");
        assert_eq!(marks[0]["offered_by"], "maxwell");
        // Her quest view carries the answer, specimen and all.
        let (standing, _) = store.quest_views("scarlett").expect("quests");
        let (_, answer) = standing
            .iter()
            .find(|(quest, _)| quest.id == directed.id)
            .expect("the directed quest");
        let (specimen_id, specimen_name, at) = answer.clone().expect("answered");
        assert_eq!(specimen_id, bear.id);
        assert_eq!(specimen_name, "Barnaby");
        assert_eq!(at, 30);

        // Answering again refuses, naming the standing thing —
        // with this specimen or with another of hers.
        let other = store
            .catalog(
                "scarlett",
                "fox.jpg",
                "Fenn",
                "s",
                CatalogPlacement::None,
                21,
            )
            .expect("catalog");
        for specimen_id in [&bear.id, &other.id] {
            assert_eq!(
                store
                    .answer_quest("scarlett", &directed.id, specimen_id, 31)
                    .expect_err("must refuse"),
                "You have answered this quest — Barnaby carries its mark."
            );
        }
        // The no-oracle sentence covers the rest alike: an
        // unknown quest, a quest not standing for the caller,
        // and a thing that is not the caller's own.
        assert_eq!(
            store
                .answer_quest("scarlett", "quest:999", &bear.id, 32)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .answer_quest("maxwell", &directed.id, &bear.id, 32)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .answer_quest("maxwell", &open.id, &bear.id, 32)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
    }

    #[test]
    fn quest_answers_ride_a_merge_and_die_with_a_drop() {
        let (_dir, store) = store();
        let first = store
            .catalog("scarlett", "a.jpg", "First", "s", CatalogPlacement::None, 1)
            .expect("catalog");
        let second = store
            .catalog(
                "scarlett",
                "b.jpg",
                "Second",
                "s",
                CatalogPlacement::None,
                2,
            )
            .expect("catalog");
        store
            .answer_quest("scarlett", "quest:1", &first.id, 10)
            .expect("answer");
        store
            .answer_quest("scarlett", "quest:2", &second.id, 11)
            .expect("answer");
        // Merging the first into the second: both marks stand
        // on the survivor's card.
        let survivor = store
            .merge_specimens("scarlett", &first.id, &second.id, 12)
            .expect("merge");
        let shown = store.specimen_json(&survivor);
        let marks = shown["quests"].as_array().expect("marks");
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0]["id"], "quest:1");
        assert_eq!(marks[1]["id"], "quest:2");
        // The answer view follows the survivor too.
        let (standing, _) = store.quest_views("scarlett").expect("quests");
        let (_, answer) = standing
            .iter()
            .find(|(quest, _)| quest.id == "quest:1")
            .expect("quest:1");
        assert_eq!(answer.clone().expect("answered").0, second.id);
        // Dropping the survivor takes its answers with it:
        // both quests stand unanswered again.
        store.drop("scarlett", &second.id).expect("drop");
        let (standing, _) = store.quest_views("scarlett").expect("quests");
        assert!(standing.iter().all(|(_, answer)| answer.is_none()));
    }

    #[test]
    fn shelves_light_for_own_and_descendant_placements_in_both_scopes() {
        let (_dir, store) = store();
        // Scarlett places a brown bear: the placement stands
        // on the deepest shelf, and lights every hole above it.
        store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "s",
                CatalogPlacement::Under("kind:brown-bear-stuffy".to_string()),
                10,
            )
            .expect("catalog");
        let mine = vec!["scarlett".to_string()];
        let family = vec!["scarlett".to_string(), "maxwell".to_string()];
        let (mine_shelves, family_shelves) = store.shelves(&mine, &family).expect("shelves");
        let hole = |shelves: &[Shelf], shelf_id: &str, hole_id: &str| -> bool {
            shelves
                .iter()
                .find(|shelf| shelf.kind.id == shelf_id)
                .unwrap_or_else(|| panic!("{shelf_id} stands as a shelf"))
                .holes
                .iter()
                .find(|hole| hole.kind.id == hole_id)
                .unwrap_or_else(|| panic!("{hole_id} stands as a hole"))
                .lit
        };
        // Every shelf with a standing child stands; a leaf
        // kind (no children) is no shelf at all.
        assert!(
            mine_shelves
                .iter()
                .any(|shelf| shelf.kind.id == "kind:made-things")
        );
        assert!(mine_shelves.iter().all(|shelf| !shelf.holes.is_empty()));
        assert!(
            mine_shelves
                .iter()
                .all(|shelf| shelf.kind.id != "kind:brown-bear-stuffy")
        );
        // Direct and descendant lighting, in both scopes.
        for shelves in [&mine_shelves, &family_shelves] {
            assert!(
                hole(shelves, "kind:bears", "kind:brown-bear-stuffy"),
                "the bear's own hole"
            );
            assert!(
                hole(shelves, "kind:stuffed-animals", "kind:bears"),
                "lit by a descendant"
            );
            assert!(
                hole(shelves, "kind:made-things", "kind:stuffed-animals"),
                "lit two shelves up"
            );
            assert!(
                !hole(shelves, "kind:stuffed-animals", "kind:dolls"),
                "an empty family stays dark"
            );
            assert!(
                !hole(shelves, "kind:made-things", "kind:tools"),
                "tools stay dark"
            );
        }
        // Maxwell's scope alone: the bear is not his, and his
        // family scope (which reaches scarlett) lights where
        // his own shelf stays dark.
        let (his_mine, his_family) = store
            .shelves(&["maxwell".to_string()], &family)
            .expect("shelves");
        assert!(!hole(&his_mine, "kind:bears", "kind:brown-bear-stuffy"));
        assert!(hole(&his_family, "kind:bears", "kind:brown-bear-stuffy"));
    }

    #[test]
    fn the_pile_counts_only_public_specimens_placed_right_here() {
        let (_dir, store) = store();
        let public = store
            .catalog(
                "scarlett",
                "a.jpg",
                "Public Bear",
                "s",
                CatalogPlacement::Under("kind:bears".to_string()),
                1,
            )
            .expect("catalog");
        store
            .catalog(
                "maxwell",
                "b.jpg",
                "Private Bear",
                "s",
                CatalogPlacement::Under("kind:bears".to_string()),
                2,
            )
            .expect("catalog");
        let child = store
            .catalog(
                "maxwell",
                "c.jpg",
                "Public Cub",
                "s",
                CatalogPlacement::Under("kind:brown-bear-stuffy".to_string()),
                3,
            )
            .expect("catalog");
        // Nothing is public yet: every pile is empty.
        assert_eq!(store.public_pile("kind:bears"), 0);
        // Clear one photograph on each of two specimens.
        for (owner, specimen, case) in [("scarlett", &public, 41_u64), ("maxwell", &child, 42_u64)]
        {
            store
                .begin_ask(owner, owner, &specimen.id, &specimen.photo_path, vec![], 10)
                .expect("ask");
            store
                .stamp_case(owner, &specimen.id, &specimen.photo_path, case)
                .expect("stamp");
            store
                .apply_verdict(case, true, "maxwell", "", 11)
                .expect("verdict");
        }
        // The pile counts the public specimens placed directly
        // on the kind — not the private one beside them, and
        // not the public one on the child shelf below.
        assert_eq!(store.public_pile("kind:bears"), 1);
        assert_eq!(store.public_pile("kind:brown-bear-stuffy"), 1);
        assert_eq!(store.public_pile("kind:stuffed-animals"), 0);
    }

    #[test]
    fn the_museum_view_shows_only_the_public_catalog() {
        let (_dir, store) = store();
        let bear = store
            .catalog(
                "scarlett",
                "bear.jpg",
                "Barnaby",
                "A bear of great dignity.",
                CatalogPlacement::Under("kind:brown-bear-stuffy".to_string()),
                100,
            )
            .expect("catalog");
        store
            .add_photo("scarlett", &bear.id, "bear-later.jpg", 200)
            .expect("add photo");
        // A second, wholly private specimen of another kind.
        store
            .catalog(
                "maxwell",
                "fern.jpg",
                "Freda",
                "s",
                CatalogPlacement::Under("kind:fern".to_string()),
                300,
            )
            .expect("catalog");
        // Only the first photograph clears the gate.
        store
            .begin_ask("scarlett", "scarlett", &bear.id, "bear.jpg", vec![], 400)
            .expect("ask");
        store
            .stamp_case("scarlett", &bear.id, "bear.jpg", 51)
            .expect("stamp");
        store
            .apply_verdict(51, true, "maxwell", "", 401)
            .expect("verdict");

        let museum = store.museum_view(999);
        assert_eq!(museum["grown_at"], 999);
        let kinds = museum["kinds"].as_array().expect("kinds");
        let ids: Vec<&str> = kinds
            .iter()
            .map(|kind| kind["id"].as_str().expect("id"))
            .collect();
        // The bear's whole line of shelves stands, and nothing
        // of the fern's: a kind stands only when its subtree
        // holds a public specimen.
        assert_eq!(
            ids,
            vec![
                "kind:made-things",
                "kind:stuffed-animals",
                "kind:bears",
                "kind:brown-bear-stuffy",
            ]
        );
        let by_id = |id: &str| {
            kinds
                .iter()
                .find(|kind| kind["id"] == id)
                .expect("kind stands")
        };
        // Piles count the public specimens placed directly on
        // each kind; ancestors carry none of their own.
        assert_eq!(by_id("kind:brown-bear-stuffy")["pile"], 1);
        assert_eq!(by_id("kind:bears")["pile"], 0);
        assert_eq!(by_id("kind:made-things")["parent_id"], Value::Null);
        assert_eq!(by_id("kind:bears")["parent_id"], "kind:stuffed-animals");
        assert!(
            !by_id("kind:bears")["line"]
                .as_str()
                .expect("line")
                .is_empty()
        );
        // The specimen stands under its own kind only, with
        // only its cleared photograph, named by its key.
        let shown = by_id("kind:brown-bear-stuffy")["specimens"]
            .as_array()
            .expect("specimens");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["id"], bear.id.as_str());
        assert_eq!(shown[0]["name"], "Barnaby");
        assert_eq!(shown[0]["story"], "A bear of great dignity.");
        assert_eq!(shown[0]["owner"], "scarlett");
        assert_eq!(shown[0]["kind_id"], "kind:brown-bear-stuffy");
        let photos = shown[0]["photos"].as_array().expect("photos");
        assert_eq!(
            photos.len(),
            1,
            "the never-asked photograph does not stand in the museum"
        );
        assert_eq!(
            photos[0],
            Value::String(museum_photo_key("scarlett", "bear.jpg"))
        );
        // The key is the SHA-256 hex of "{owner}\n{photo_path}".
        {
            use sha2::{Digest, Sha256};
            let digest = Sha256::digest("scarlett\nbear.jpg".as_bytes());
            let mut hex = String::new();
            for byte in digest {
                hex.push_str(&format!("{byte:02x}"));
            }
            assert_eq!(photos[0], Value::String(hex));
        }
        assert!(
            by_id("kind:bears")["specimens"]
                .as_array()
                .expect("specimens")
                .is_empty()
        );
        // The push's photo refs carry exactly the cleared one.
        let refs = store.museum_photo_refs();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].1, "scarlett");
        assert_eq!(refs[0].2, "bear.jpg");
        assert_eq!(refs[0].0, museum_photo_key("scarlett", "bear.jpg"));
    }
}
