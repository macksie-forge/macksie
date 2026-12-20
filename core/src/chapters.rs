//! CHAPTERS — the stewards and Table chapters of places
//! (COMMONS-WORLD.md §5, Slice 3: chapters and stewards).
//!
//! A place governs itself as it grows, by the design's own
//! thresholds (§5.1), and this store keeps the little record
//! that self-government needs — `place-chapters.json` (0600,
//! tmp+rename through the atomic private-file helper), one
//! record per place that has any chapter business: who stands
//! in its standing pool, who holds its stewardship, what
//! welcome words its steward speaks, which of its board's
//! posts stand pinned, and which duty-holders the place itself
//! has seated.
//!
//! Everything else about a chapter is DERIVED, never stored:
//! the seats, the council, and the lot are pure readings of
//! (the place's declarers, this record), recomputed on every
//! read — so a chapter can never drift from the place it
//! serves, a member who leaves takes their standing with them
//! the moment they go, and the lot is recomputable by anyone
//! from the pool it was drawn from, exactly as a Table panel
//! is (§16.4's law, carried by [`crate::table::draw_panel`]).
//!
//! The offices, as the design speaks them:
//!
//! - THE STEWARD (§5.1, village tier, 9–32 members): one
//!   member of the place volunteers and is named publicly.
//!   The steward's powers are housekeeping only — welcoming
//!   (the place's welcome words), pinning (the board's pinned
//!   posts), and carrying cases to the Table. Judgement is
//!   not housekeeping and is never the steward's.
//! - THE CHAPTER (§5.2, at 33 members): three seated members
//!   of the place, voluntary seats from the standing pool —
//!   the Round Table's own shape replicated per place: sitting
//!   is voluntary, cases are automatic, majority executes,
//!   the ledger is public. A chapter hears the ordinary cases
//!   of its place's rooms; appeals from it, Hunt-class
//!   matters until the place seats its own duty-holders, and
//!   inter-place cases stay with the founding Table (§5.3).
//! - THE CITY (§5.1, at 333 members): the chapter's seats are
//!   drawn BY LOT from the standing pool (sortition), the
//!   steward becomes a small council of three, and the place
//!   may seat its own Hunt duty-holders, who join the one
//!   kingdom roster through the accounts record (HUNT.md §7).
//!
//! Who may hold any of it: a member OF the place — one who
//! declared it, home, roots, or road (the same declarers the
//! place's member count counts). Belonging wider than that
//! (a descendant's declarer) reads and posts, but does not
//! hold the place's own offices. Family accounts never
//! declare, so they never hold an office: the membership
//! refusal is their road's whole answer, as at declare.
//!
//! A chapter that falls below 33 does not dissolve mid-case
//! (§5.3): its drawn panels stand in their cases and finish
//! them; new cases return to the founding Table in trust at
//! the next vacancy. That rule lives in the vote road's court
//! reading (see `routes::table`), which is why the seats
//! here are a derivation and not a bench that can be emptied
//! under a standing case.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    places::tier_word,
    table::draw_panel,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const CHAPTERS_FILE: &str = "place-chapters.json";

/// The village threshold (§5.1): at nine members a place may
/// seat a steward.
pub const STEWARD_MIN_MEMBERS: usize = 9;
/// The chapter threshold (§5.1): at thirty-three members a
/// place may seat its own chapter of the Round Table.
pub const CHAPTER_MIN_MEMBERS: usize = 33;
/// The city threshold (§5.1): at three hundred thirty-three
/// members a place stands in full — sortition, a council of
/// three, and its own Hunt duty-holders.
pub const CITY_MIN_MEMBERS: usize = 333;
/// A chapter is three seated members (§5.2.1).
pub const CHAPTER_SEATS: usize = 3;

/// One place's chapter record, as the file keeps it. Only
/// what cannot be derived is stored: the pool in the order
/// its members stood up, the steward and the day they stood,
/// the duty-holders this place seated, the welcome words,
/// and the pinned posts.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PlaceChapter {
    /// The standing pool: members of the place who volunteered
    /// for chapter duty, in the order they stood up. Below the
    /// city tier the first three hold the chapter's seats; at
    /// the city tier the lot draws from this pool.
    #[serde(default)]
    pub pool: Vec<String>,
    /// The steward: one volunteer member, named publicly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steward: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steward_since: Option<u64>,
    /// The Hunt duty-holders THIS place has seated (the city
    /// tier's own roster, HUNT.md §7). The grant itself rides
    /// the accounts record — the kingdom's one roster — and
    /// this list remembers whose hand seated them, so a place
    /// lifts only its own.
    #[serde(default)]
    pub duty_holders: Vec<String>,
    /// The place's welcome words, set by its steward (or, in
    /// a city, its council): the first words of the room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub welcome_words: Option<String>,
    /// The place board's pinned posts, in the order pinned —
    /// the steward's housekeeping, read by the room.
    #[serde(default)]
    pub pins: Vec<String>,
    #[serde(default)]
    pub updated_at: u64,
}

/// The city tier's lot, as a reading speaks it: the draw is a
/// pure function of the pool, so what is published is the
/// basis it was drawn from and the pool it was drawn over —
/// anyone may recompute the bench from those two facts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sortition {
    /// The seats draw's basis string (the council's draw is
    /// the same pool under its own basis, spoken in the
    /// module's head: `chapter-council|…`).
    pub basis: String,
    /// How many names stood in the pool the lot drew from.
    pub pool_size: usize,
}

/// One place's chapter, read whole: the stored record derived
/// against the place's living declarers. Every name here is
/// an office the design itself names publicly — the steward
/// is named (§5.1), the seats sit in the open (§5.2), the
/// pool stands public so its lot can be recomputed, and the
/// duty roster is listed (HUNT.md §7). The people shelf's
/// rule is untouched: this is the place's government, never
/// its member roster.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChapterView {
    pub place_id: String,
    pub member_count: usize,
    /// The §5.1 tier word for the place's size.
    pub tier: String,
    /// The steward, while the office stands apart (below the
    /// city tier). In a city the steward's name stands first
    /// on the council instead.
    pub steward: Option<String>,
    pub steward_since: Option<u64>,
    /// The council of three (the city tier): the steward
    /// grown into a small council — the steward first while
    /// they stand, the rest drawn by lot from the pool.
    pub council: Vec<String>,
    /// The chapter's seats: the first three of the pool below
    /// the city tier; drawn by lot from the pool in a city.
    pub seats: Vec<String>,
    /// The chapter stands — the place may judge its own
    /// ordinary cases — when it holds 33 members and all
    /// three seats stand filled.
    pub chapter_stands: bool,
    /// The standing pool, pruned to the place's living
    /// declarers, in the order they stood up.
    pub pool: Vec<String>,
    /// The lot, in a city; nothing below it.
    pub sortition: Option<Sortition>,
    /// The duty-holders this place has seated, pruned to its
    /// living declarers.
    pub duty_holders: Vec<String>,
    pub welcome_words: Option<String>,
    pub pins: Vec<String>,
}

impl ChapterView {
    /// Whether `member` holds this place's stewardship — the
    /// steward below the city tier, a councillor in a city.
    /// The housekeeping hand: welcome words, pins, and (in a
    /// city, for duty) the council's acts ride this.
    pub fn holds_stewardship(&self, member: &str) -> bool {
        self.steward.as_deref() == Some(member) || self.council.iter().any(|name| name == member)
    }

    /// Whether `member` sits on this place's chapter.
    pub fn seated(&self, member: &str) -> bool {
        self.seats.iter().any(|name| name == member)
    }
}

/// Derive one place's chapter from its record and its living
/// declarers. Pure: the same record and the same declarers
/// always read the same chapter, on every house, forever.
fn derive(place_id: &str, record: Option<&PlaceChapter>, declarers: &[String]) -> ChapterView {
    let count = declarers.len();
    let empty = PlaceChapter::default();
    let record = record.unwrap_or(&empty);
    let is_declarer = |name: &String| declarers.iter().any(|declarer| declarer == name);
    let mut pool: Vec<String> = Vec::new();
    for name in &record.pool {
        if is_declarer(name) && !pool.contains(name) {
            pool.push(name.clone());
        }
    }
    let steward = record.steward.clone().filter(|name| is_declarer(name));
    let steward_since = if steward.is_some() {
        record.steward_since
    } else {
        None
    };
    let duty_holders: Vec<String> = record
        .duty_holders
        .iter()
        .filter(|name| is_declarer(name))
        .cloned()
        .collect();
    let (seats, council, sortition) = if count >= CITY_MIN_MEMBERS {
        // The lot: canonical (sorted) pool, the place's own
        // bases — recomputable by anyone, trusted by no one.
        let mut canonical = pool.clone();
        canonical.sort();
        let seats_basis = format!("chapter-lot|place:{place_id}|pool:{}", canonical.join(","));
        let seats = draw_panel(&seats_basis, &canonical, CHAPTER_SEATS);
        let council_basis = format!(
            "chapter-council|place:{place_id}|pool:{}",
            canonical.join(",")
        );
        let council = match &steward {
            Some(steward) => {
                let rest: Vec<String> = canonical
                    .iter()
                    .filter(|name| *name != steward)
                    .cloned()
                    .collect();
                let mut council = vec![steward.clone()];
                council.extend(draw_panel(&council_basis, &rest, CHAPTER_SEATS - 1));
                council
            }
            None => draw_panel(&council_basis, &canonical, CHAPTER_SEATS),
        };
        (
            seats,
            council,
            Some(Sortition {
                basis: seats_basis,
                pool_size: pool.len(),
            }),
        )
    } else {
        (
            pool.iter().take(CHAPTER_SEATS).cloned().collect(),
            Vec::new(),
            None,
        )
    };
    let chapter_stands = count >= CHAPTER_MIN_MEMBERS && seats.len() >= CHAPTER_SEATS;
    ChapterView {
        place_id: place_id.to_string(),
        member_count: count,
        tier: tier_word(count).to_string(),
        steward: if count >= CITY_MIN_MEMBERS {
            None
        } else {
            steward.clone()
        },
        steward_since,
        council,
        seats,
        chapter_stands,
        pool,
        sortition,
        duty_holders,
        welcome_words: record.welcome_words.clone(),
        pins: record.pins.clone(),
    }
}

type ChaptersData = BTreeMap<String, PlaceChapter>;

/// File-backed store for place chapters: one JSON file
/// holding `{place_id: chapter record}`, 0600, tmp+rename.
pub struct ChaptersStore {
    path: PathBuf,
    data: Mutex<ChaptersData>,
}

pub fn load_chapters_store(base_dir: Option<&Path>) -> AppResult<ChaptersStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    ChaptersStore::load_from_path(dir.join(CHAPTERS_FILE))
}

impl ChaptersStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: ChaptersData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            if bytes.is_empty() {
                ChaptersData::default()
            } else {
                serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not parse the chapters store: {error}"))?
            }
        } else {
            ChaptersData::default()
        };
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn save(&self, data: &ChaptersData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the chapters store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, ChaptersData>> {
        self.data
            .lock()
            .map_err(|_| "Chapters lock failed".to_string())
    }

    /// One place's chapter, read whole against its living
    /// declarers (the places store's own list for the place).
    pub fn view(&self, place_id: &str, declarers: &[String]) -> AppResult<ChapterView> {
        let data = self.lock()?;
        Ok(derive(place_id, data.get(place_id), declarers))
    }

    /// Every place this store holds a record for.
    pub fn known_places(&self) -> AppResult<Vec<String>> {
        let data = self.lock()?;
        Ok(data.keys().cloned().collect())
    }

    /// The places whose own list names `member` a duty-holder
    /// they seated — the lift road's question: a place lifts
    /// only its own seating, and the kingdom grant comes off
    /// only when no place's list still names them.
    pub fn duty_places(&self, member: &str) -> AppResult<Vec<String>> {
        let data = self.lock()?;
        Ok(data
            .iter()
            .filter(|(_, record)| record.duty_holders.iter().any(|name| name == member))
            .map(|(place_id, _)| place_id.clone())
            .collect())
    }

    /// One mutation's shape: open the place's record, derive
    /// its living view for the act's own gates, change the
    /// record, prune what the leaving already ended, save,
    /// and answer the view as it now stands.
    fn act(
        &self,
        place_id: &str,
        declarers: &[String],
        now: u64,
        change: impl FnOnce(&mut PlaceChapter, &ChapterView) -> AppResult<()>,
    ) -> AppResult<ChapterView> {
        let mut data = self.lock()?;
        let mut record = data.get(place_id).cloned().unwrap_or_default();
        let view = derive(place_id, Some(&record), declarers);
        change(&mut record, &view)?;
        // Writes heal: what a leaving already ended leaves
        // the stored record too, the next time any hand
        // touches the place.
        record
            .pool
            .retain(|name| declarers.iter().any(|declarer| declarer == name));
        record
            .duty_holders
            .retain(|name| declarers.iter().any(|declarer| declarer == name));
        if record
            .steward
            .as_ref()
            .is_some_and(|name| !declarers.iter().any(|declarer| declarer == name))
        {
            record.steward = None;
            record.steward_since = None;
        }
        record.updated_at = now;
        data.insert(place_id.to_string(), record);
        let view = derive(place_id, data.get(place_id), declarers);
        self.save(&data)?;
        Ok(view)
    }

    /// Stand for the place's chapter, or stand down. Standing
    /// is a member-of-the-place act: only a declarer of this
    /// very place joins its pool. Standing down is free and
    /// needs no one's leave — and a seat it empties below the
    /// city tier passes to the next of the pool by the
    /// derivation itself.
    pub fn volunteer(
        &self,
        place_id: &str,
        member: &str,
        declarers: &[String],
        stand: bool,
        now: u64,
    ) -> AppResult<ChapterView> {
        if stand && !declarers.iter().any(|declarer| declarer == member) {
            return Err(
                "Only a member of this place can stand for its chapter. Declare this place — home, roots, or road — and the standing is yours."
                    .to_string(),
            );
        }
        self.act(place_id, declarers, now, |record, _view| {
            if stand {
                if !record.pool.iter().any(|name| name == member) {
                    record.pool.push(member.to_string());
                }
            } else {
                record.pool.retain(|name| name != member);
            }
            Ok(())
        })
    }

    /// Stand as the place's steward, or step down. The office
    /// opens at the village tier — nine members — and is a
    /// volunteer post: a member of the place stands, and
    /// stands named. A new volunteer standing takes the post
    /// from the old (the office is a duty, not a property);
    /// stepping down is the holder's own act.
    pub fn steward(
        &self,
        place_id: &str,
        member: &str,
        declarers: &[String],
        stand: bool,
        now: u64,
    ) -> AppResult<ChapterView> {
        if stand {
            if declarers.len() < STEWARD_MIN_MEMBERS {
                return Err(
                    "A place seats a steward at nine members, when it stands as a village. This place does not stand there yet."
                        .to_string(),
                );
            }
            if !declarers.iter().any(|declarer| declarer == member) {
                return Err(
                    "Only a member of this place can stand as its steward. Declare this place — home, roots, or road — and the standing is yours."
                        .to_string(),
                );
            }
        }
        self.act(place_id, declarers, now, |record, _view| {
            if stand {
                if record.steward.as_deref() != Some(member) {
                    record.steward = Some(member.to_string());
                    record.steward_since = Some(now);
                }
            } else {
                if record.steward.as_deref() != Some(member) {
                    return Err("You do not hold this place's stewardship.".to_string());
                }
                record.steward = None;
                record.steward_since = None;
            }
            Ok(())
        })
    }

    /// Set the place's welcome words — the steward's
    /// housekeeping (the council's, in a city). Empty words
    /// clear the welcome.
    pub fn set_welcome(
        &self,
        place_id: &str,
        member: &str,
        declarers: &[String],
        words: &str,
        now: u64,
    ) -> AppResult<ChapterView> {
        self.act(place_id, declarers, now, |record, view| {
            if !view.holds_stewardship(member) {
                return Err(
                    "The welcome words are set by this place's steward — the housekeeping is theirs."
                        .to_string(),
                );
            }
            let words = words.trim();
            record.welcome_words = if words.is_empty() {
                None
            } else {
                Some(words.to_string())
            };
            Ok(())
        })
    }

    /// Pin or unpin one of the place board's posts — the
    /// steward's housekeeping. Whether the post stands on the
    /// board at all is the road's check (the board lives in
    /// the Plaza store); here the pin is only kept.
    pub fn pin(
        &self,
        place_id: &str,
        member: &str,
        declarers: &[String],
        post_id: &str,
        pinned: bool,
        now: u64,
    ) -> AppResult<ChapterView> {
        self.act(place_id, declarers, now, |record, view| {
            if !view.holds_stewardship(member) {
                return Err(
                    "Pinning is this place's steward's housekeeping — it is not yours to do."
                        .to_string(),
                );
            }
            if pinned {
                if !record.pins.iter().any(|pin| pin == post_id) {
                    record.pins.push(post_id.to_string());
                }
            } else {
                record.pins.retain(|pin| pin != post_id);
            }
            Ok(())
        })
    }

    /// Seat or lift one of the place's own Hunt duty-holders
    /// (the city tier; HUNT.md §7). The council seats; the
    /// target is one of the place's own members. The answer
    /// carries whether the place's list changed, so the road
    /// can carry the grant onto the accounts record — the
    /// kingdom's one roster — exactly when a seating is new
    /// or a lift leaves the name on no place's list.
    pub fn seat_duty(
        &self,
        place_id: &str,
        member: &str,
        declarers: &[String],
        target: &str,
        seat: bool,
        now: u64,
    ) -> AppResult<(ChapterView, bool)> {
        let mut changed = false;
        let view = self.act(place_id, declarers, now, |record, view| {
            if declarers.len() < CITY_MIN_MEMBERS {
                return Err(
                    "A place seats its own Hunt duty-holders at 333 members, when it stands as a city in full. Until then the Hunt's duty stays with the founding Table's roster."
                        .to_string(),
                );
            }
            if !view.council.iter().any(|name| name == member) {
                return Err(
                    "Duty-holders here are seated by this place's council — the steward grown into three."
                        .to_string(),
                );
            }
            if seat {
                if !declarers.iter().any(|declarer| declarer == target) {
                    return Err(
                        "A duty-holder is seated from this place's own members.".to_string(),
                    );
                }
                if !record.duty_holders.iter().any(|name| name == target) {
                    record.duty_holders.push(target.to_string());
                    changed = true;
                }
            } else if record.duty_holders.iter().any(|name| name == target) {
                record.duty_holders.retain(|name| name != target);
                changed = true;
            }
            Ok(())
        })?;
        Ok((view, changed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, ChaptersStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store =
            ChaptersStore::load_from_path(dir.path().join(CHAPTERS_FILE)).expect("chapters store");
        (dir, store)
    }

    fn names(prefix: &str, count: usize) -> Vec<String> {
        (1..=count)
            .map(|index| format!("{prefix}{index:03}"))
            .collect()
    }

    const PLACE: &str = "pl:US:FL:Okaloosa:4152311";

    #[test]
    fn an_unrecorded_place_reads_an_empty_chapter() {
        let (_dir, store) = store();
        let view = store.view(PLACE, &names("m", 40)).expect("view");
        assert_eq!(view.member_count, 40);
        assert_eq!(view.tier, "chapter");
        assert!(view.pool.is_empty());
        assert!(view.seats.is_empty());
        assert!(!view.chapter_stands);
        assert_eq!(view.steward, None);
        assert!(view.sortition.is_none());
    }

    #[test]
    fn the_steward_stands_at_nine_and_not_before() {
        let (_dir, store) = store();
        let eight = names("m", 8);
        let refused = store.steward(PLACE, "m001", &eight, true, 10);
        assert!(
            refused
                .expect_err("eight is a hearth, not a village")
                .contains("nine members")
        );
        let nine = names("m", 9);
        let view = store
            .steward(PLACE, "m001", &nine, true, 10)
            .expect("stand");
        assert_eq!(view.steward.as_deref(), Some("m001"));
        assert_eq!(view.steward_since, Some(10));
        assert_eq!(view.tier, "village");
        // A stranger to the place cannot stand.
        let refused = store.steward(PLACE, "outsider", &nine, true, 11);
        assert!(
            refused
                .expect_err("not a member of the place")
                .contains("Only a member of this place")
        );
        // Stepping down is the holder's own act.
        let refused = store.steward(PLACE, "m002", &nine, false, 12);
        assert!(
            refused
                .expect_err("not the holder")
                .contains("You do not hold")
        );
        let view = store
            .steward(PLACE, "m001", &nine, false, 13)
            .expect("down");
        assert_eq!(view.steward, None);
    }

    #[test]
    fn the_chapter_seats_the_first_three_of_the_pool_at_thirty_three() {
        let (_dir, store) = store();
        let members = names("m", 33);
        for (index, member) in members.iter().take(4).enumerate() {
            store
                .volunteer(PLACE, member, &members, true, 20 + index as u64)
                .expect("volunteer");
        }
        let view = store.view(PLACE, &members).expect("view");
        assert_eq!(view.pool.len(), 4);
        assert_eq!(view.seats, vec!["m001", "m002", "m003"]);
        assert!(view.chapter_stands);
        // Two volunteers are a pool, not a chapter.
        let small = names("s", 33);
        store
            .volunteer("pl:SMALL", "s001", &small, true, 30)
            .expect("volunteer");
        store
            .volunteer("pl:SMALL", "s002", &small, true, 31)
            .expect("volunteer");
        let view = store.view("pl:SMALL", &small).expect("view");
        assert_eq!(view.seats.len(), 2);
        assert!(!view.chapter_stands);
        // Below 33 the pool stands ready but no chapter sits.
        let fewer = names("m", 32);
        let view = store.view(PLACE, &fewer).expect("view");
        assert!(!view.chapter_stands);
        assert_eq!(view.tier, "village");
    }

    #[test]
    fn a_vacancy_passes_the_seat_to_the_next_of_the_pool() {
        let (_dir, store) = store();
        let members = names("m", 40);
        for member in members.iter().take(4) {
            store
                .volunteer(PLACE, member, &members, true, 40)
                .expect("v");
        }
        store
            .volunteer(PLACE, "m001", &members, false, 41)
            .expect("stand down");
        let view = store.view(PLACE, &members).expect("view");
        assert_eq!(view.seats, vec!["m002", "m003", "m004"]);
        assert!(view.chapter_stands);
    }

    #[test]
    fn a_leaving_member_takes_their_standing_with_them() {
        let (_dir, store) = store();
        let members = names("m", 33);
        for member in members.iter().take(3) {
            store
                .volunteer(PLACE, member, &members, true, 50)
                .expect("v");
        }
        store.steward(PLACE, "m001", &members, true, 51).expect("s");
        // m001 leaves the place: the derivation forgets them
        // everywhere at once — pool, seat, and stewardship.
        let remaining: Vec<String> = members.iter().skip(1).cloned().collect();
        let view = store.view(PLACE, &remaining).expect("view");
        assert!(!view.pool.iter().any(|name| name == "m001"));
        assert_eq!(view.steward, None);
        assert!(!view.chapter_stands);
    }

    #[test]
    fn the_city_lot_is_deterministic_and_recomputable() {
        let (_dir, store) = store();
        let members = names("m", 340);
        for member in members.iter().take(9) {
            store
                .volunteer(PLACE, member, &members, true, 60)
                .expect("v");
        }
        let first = store.view(PLACE, &members).expect("view");
        let second = store.view(PLACE, &members).expect("view");
        assert_eq!(first, second);
        assert_eq!(first.tier, "city in full");
        assert_eq!(first.seats.len(), 3);
        assert_eq!(first.council.len(), 3);
        let sortition = first.sortition.clone().expect("the lot stands");
        assert_eq!(sortition.pool_size, 9);
        // Recompute the bench from the published basis and the
        // pool, exactly as any member may: same lot, same bench.
        let mut canonical = first.pool.clone();
        canonical.sort();
        assert_eq!(draw_panel(&sortition.basis, &canonical, 3), first.seats);
        // The seats are drawn from the pool, never invented.
        for seat in &first.seats {
            assert!(first.pool.contains(seat));
        }
    }

    #[test]
    fn the_council_carries_the_steward_first() {
        let (_dir, store) = store();
        let members = names("m", 333);
        store.steward(PLACE, "m007", &members, true, 70).expect("s");
        for member in members.iter().take(6) {
            store
                .volunteer(PLACE, member, &members, true, 71)
                .expect("v");
        }
        let view = store.view(PLACE, &members).expect("view");
        assert_eq!(view.council.first().map(String::as_str), Some("m007"));
        assert_eq!(view.council.len(), 3);
        // In a city the steward's name stands on the council,
        // not apart.
        assert_eq!(view.steward, None);
        assert!(view.holds_stewardship("m007"));
    }

    #[test]
    fn duty_seating_waits_for_the_city_and_the_council() {
        let (_dir, store) = store();
        let members = names("m", 100);
        for member in members.iter().take(3) {
            store
                .volunteer(PLACE, member, &members, true, 80)
                .expect("v");
        }
        let refused = store.seat_duty(PLACE, "m001", &members, "m050", true, 81);
        assert!(
            refused
                .expect_err("a chapter-tier place seats no duty")
                .contains("333 members")
        );
        let city = names("m", 333);
        for member in city.iter().take(5) {
            store.volunteer(PLACE, member, &city, true, 82).expect("v");
        }
        let view = store.view(PLACE, &city).expect("view");
        let councillor = view.council[0].clone();
        let outsider = city
            .iter()
            .find(|name| !view.council.contains(name))
            .expect("a non-councillor")
            .clone();
        let refused = store.seat_duty(PLACE, &outsider, &city, "m050", true, 83);
        assert!(
            refused
                .expect_err("only the council seats duty")
                .contains("council")
        );
        let (view, changed) = store
            .seat_duty(PLACE, &councillor, &city, "m050", true, 84)
            .expect("seat duty");
        assert!(changed);
        assert_eq!(view.duty_holders, vec!["m050"]);
        assert_eq!(store.duty_places("m050").expect("places"), vec![PLACE]);
        // Seating twice changes nothing the second time.
        let (_view, changed) = store
            .seat_duty(PLACE, &councillor, &city, "m050", true, 85)
            .expect("again");
        assert!(!changed);
        // The lift is the council's too.
        let (view, changed) = store
            .seat_duty(PLACE, &councillor, &city, "m050", false, 86)
            .expect("lift");
        assert!(changed);
        assert!(view.duty_holders.is_empty());
    }

    #[test]
    fn welcome_and_pins_are_the_stewards_housekeeping() {
        let (_dir, store) = store();
        let members = names("m", 12);
        store.steward(PLACE, "m001", &members, true, 90).expect("s");
        let refused = store.set_welcome(PLACE, "m002", &members, "Hello.", 91);
        assert!(refused.expect_err("not the steward").contains("steward"));
        let view = store
            .set_welcome(PLACE, "m001", &members, "  Welcome to the hearth. ", 92)
            .expect("welcome");
        assert_eq!(
            view.welcome_words.as_deref(),
            Some("Welcome to the hearth.")
        );
        let refused = store.pin(PLACE, "m002", &members, "post-1", true, 93);
        assert!(refused.expect_err("not the steward").contains("steward"));
        let view = store
            .pin(PLACE, "m001", &members, "post-1", true, 94)
            .expect("pin");
        assert_eq!(view.pins, vec!["post-1"]);
        let view = store
            .pin(PLACE, "m001", &members, "post-1", false, 95)
            .expect("unpin");
        assert!(view.pins.is_empty());
        // Empty words clear the welcome.
        let view = store
            .set_welcome(PLACE, "m001", &members, " ", 96)
            .expect("clear");
        assert_eq!(view.welcome_words, None);
    }

    #[test]
    fn the_record_survives_a_reload() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(CHAPTERS_FILE);
        let members = names("m", 33);
        {
            let store = ChaptersStore::load_from_path(path.clone()).expect("store");
            for member in members.iter().take(3) {
                store
                    .volunteer(PLACE, member, &members, true, 100)
                    .expect("v");
            }
            store
                .steward(PLACE, "m002", &members, true, 101)
                .expect("s");
        }
        let store = ChaptersStore::load_from_path(path).expect("reload");
        let view = store.view(PLACE, &members).expect("view");
        assert!(view.chapter_stands);
        assert_eq!(view.steward.as_deref(), Some("m002"));
        assert_eq!(store.known_places().expect("known"), vec![PLACE]);
    }
}
