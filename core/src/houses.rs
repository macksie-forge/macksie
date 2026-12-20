//! HOUSES — a member's business as a named house inside the
//! kingdom (MEETINGS-AND-WORK.md §4.5, slice W3): not a separate
//! account class, a named thing a member holds. One owner, the
//! hands the owner names, and customers, who need no role to
//! buy. The house's furniture is five existing rooms with one
//! name over the door — a Work Board section (W1), a shop (item
//! (e)), a persistent meeting room (M1/M2), a Papers drawer
//! (W2), and its Ledger face (§4.3, in `crate::ledger`). This
//! module is the name over the door: the house record itself,
//! and the membership helper the other rooms ask.
//!
//! Storage follows the work/papers idiom: the houses rest in
//! `houses.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper).

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const HOUSES_FILE: &str = "houses.json";

/// The one plain sentence a family account is answered with on
/// every Houses road (MEETINGS-AND-WORK §5: business rooms are
/// absent in the family version — no houses).
pub const FAMILY_WORDS: &str =
    "A family member cannot use Houses. The family version has no Houses.";

pub const NAME_MAX_CHARS: usize = 80;

/// One named house (§4.5): an owner, and the hands the owner
/// names. Customers hold no role and stand nowhere in this
/// record — anyone may buy from a house.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct House {
    pub id: String,
    pub name: String,
    pub owner: String,
    #[serde(default)]
    pub hands: Vec<String>,
    pub created_at: u64,
}

/// Whether `name` stands in this house: its owner or one of
/// its hands. This is the helper the house's rooms ask — the
/// Board, the meeting room, the Papers, and the Ledger all
/// speak of the house's own people in this one shape.
pub fn is_house_member(house: &House, name: &str) -> bool {
    let name = name.trim().to_lowercase();
    house.owner == name || house.hands.iter().any(|hand| hand == &name)
}

/// Whether `name` may work under this house's name: the owner
/// or a hand. The same standing as `is_house_member` today —
/// a house holds no third role — kept as its own name because
/// the rooms ask the two questions in two places.
pub fn is_house_hand_or_owner(house: &House, name: &str) -> bool {
    is_house_member(house, name)
}

/// A house as the roads show it.
pub fn house_json(house: &House) -> Value {
    json!({
        "id": house.id,
        "name": house.name,
        "owner": house.owner,
        "hands": house.hands,
        "created_at": house.created_at,
    })
}

/// The small house face other rooms carry on their own views:
/// the id and the name over the door, nothing more.
pub fn house_ref_json(house: &House) -> Value {
    json!({ "id": house.id, "name": house.name })
}

#[derive(Default, Deserialize, Serialize)]
struct HousesData {
    #[serde(default)]
    houses: Vec<House>,
}

/// File-backed store for the houses: one snapshot file.
pub struct HousesStore {
    path: PathBuf,
    inner: Mutex<HousesData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

fn family_refusal(accounts: &AccountsStore, caller: &str) -> AppResult<()> {
    if accounts.is_family(caller) {
        return Err(FAMILY_WORDS.to_string());
    }
    Ok(())
}

fn no_such_house() -> String {
    "No such house.".to_string()
}

pub fn load_houses_store(base_dir: Option<&Path>) -> AppResult<HousesStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    HousesStore::load_from_path(dir.join(HOUSES_FILE))
}

impl HousesStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: HousesData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the houses store: {error}"))?
        } else {
            HousesData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &HousesData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the houses store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Found a house: the caller stands as its owner, with no
    /// hands yet. A family account holds no house (§5).
    pub fn create_house(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        name: &str,
        now: u64,
    ) -> AppResult<House> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
            return Err("A house's name is 1 to 80 letters.".to_string());
        }
        let house = House {
            id: Uuid::new_v4().to_string(),
            name,
            owner: caller,
            hands: Vec::new(),
            created_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Houses lock failed".to_string())?;
        data.houses.push(house.clone());
        self.save(&data)?;
        Ok(house)
    }

    /// Every house the caller owns or is a hand in, oldest first.
    pub fn houses_for(&self, caller: &str) -> AppResult<Vec<House>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Houses lock failed".to_string())?;
        Ok(data
            .houses
            .iter()
            .filter(|house| is_house_member(house, &caller))
            .cloned()
            .collect())
    }

    /// One house by its id, with no seat asked: the internal
    /// look the house's other rooms use before they ask their
    /// own membership question.
    pub fn house(&self, id: &str) -> AppResult<Option<House>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Houses lock failed".to_string())?;
        Ok(data.houses.iter().find(|house| house.id == id).cloned())
    }

    /// One house as the caller may know it: `None` when the
    /// house does not stand OR the caller stands outside it —
    /// the house's no-oracle shape, so the two are one answer.
    pub fn house_for_member(&self, id: &str, caller: &str) -> AppResult<Option<House>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Houses lock failed".to_string())?;
        Ok(data
            .houses
            .iter()
            .find(|house| house.id == id && is_house_member(house, &caller))
            .cloned())
    }

    /// Name a hand, or let one go: the owner only, and the
    /// member must stand in this house's kingdom. The owner is
    /// never a hand — adding the owner refuses plainly, and the
    /// owner cannot be removed. A caller who is not the owner
    /// learns nothing: the no-oracle answer.
    pub fn set_hand(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        member: &str,
        action: &str,
        _now: u64,
    ) -> AppResult<House> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let member = normalize(member);
        let action = action.trim().to_ascii_lowercase();
        if action != "add" && action != "remove" {
            return Err("A hand is added or removed.".to_string());
        }
        if !accounts.member_exists(&member) {
            return Err(format!("No member named '{member}' stands in this house."));
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Houses lock failed".to_string())?;
        let house = data
            .houses
            .iter_mut()
            .find(|house| house.id == id)
            .ok_or_else(no_such_house)?;
        if house.owner != caller {
            return Err(no_such_house());
        }
        if member == house.owner {
            return Err(if action == "add" {
                "The owner already stands at the head of this house.".to_string()
            } else {
                "The owner of a house cannot be removed.".to_string()
            });
        }
        if action == "add" {
            if !house.hands.iter().any(|hand| hand == &member) {
                house.hands.push(member);
            }
        } else {
            if !house.hands.iter().any(|hand| hand == &member) {
                return Err("That member is not a hand of this house.".to_string());
            }
            house.hands.retain(|hand| hand != &member);
        }
        let house = house.clone();
        self.save(&data)?;
        Ok(house)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    fn store() -> (tempfile::TempDir, HousesStore) {
        let dir = tempdir().expect("tempdir");
        let store = HousesStore::load_from_path(dir.path().join("houses.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn create_validates_and_lists_by_seat() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, houses) = store();
        assert!(houses.create_house(&accounts, "knight", "  ", 100).is_err());
        assert!(
            houses
                .create_house(&accounts, "knight", &"x".repeat(81), 100)
                .is_err()
        );
        let house = houses
            .create_house(&accounts, "knight", "Knight's Shirts", 100)
            .expect("house");
        assert_eq!(house.owner, "knight");
        assert!(house.hands.is_empty());
        // The owner sees it; a stranger does not, and cannot
        // learn that it stands.
        assert_eq!(houses.houses_for("knight").expect("list").len(), 1);
        assert!(houses.houses_for("sage").expect("list").is_empty());
        assert!(
            houses
                .house_for_member(&house.id, "sage")
                .expect("view")
                .is_none()
        );
        assert!(
            houses
                .house_for_member(&house.id, "knight")
                .expect("view")
                .is_some()
        );
    }

    #[test]
    fn hands_rules() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, houses) = store();
        let house = houses
            .create_house(&accounts, "knight", "Knight's Shirts", 100)
            .expect("house");
        // A member who does not stand cannot be named.
        assert!(
            houses
                .set_hand(&accounts, &house.id, "knight", "ghost", "add", 110)
                .is_err()
        );
        // The owner cannot be added as a hand, nor removed.
        let error = houses
            .set_hand(&accounts, &house.id, "knight", "knight", "add", 110)
            .unwrap_err();
        assert!(error.contains("already stands"), "{error}");
        let error = houses
            .set_hand(&accounts, &house.id, "knight", "knight", "remove", 110)
            .unwrap_err();
        assert!(error.contains("cannot be removed"), "{error}");
        // A non-owner learns nothing, not even that the house stands.
        let error = houses
            .set_hand(&accounts, &house.id, "sage", "dame", "add", 110)
            .unwrap_err();
        assert_eq!(error, "No such house.");
        // Add, read as a member, remove.
        let house = houses
            .set_hand(&accounts, &house.id, "knight", "dame", "add", 120)
            .expect("add hand");
        assert_eq!(house.hands, vec!["dame".to_string()]);
        assert!(is_house_member(&house, "dame"));
        assert!(is_house_hand_or_owner(&house, "knight"));
        assert!(!is_house_member(&house, "sage"));
        assert_eq!(houses.houses_for("dame").expect("list").len(), 1);
        // Adding the same hand twice stands once.
        let house = houses
            .set_hand(&accounts, &house.id, "knight", "dame", "add", 121)
            .expect("add again");
        assert_eq!(house.hands.len(), 1);
        let house = houses
            .set_hand(&accounts, &house.id, "knight", "dame", "remove", 130)
            .expect("remove hand");
        assert!(house.hands.is_empty());
        // Removing a hand who is not one refuses plainly.
        assert!(
            houses
                .set_hand(&accounts, &house.id, "knight", "dame", "remove", 131)
                .is_err()
        );
        // A word that is not an action refuses plainly.
        assert!(
            houses
                .set_hand(&accounts, &house.id, "knight", "dame", "invite", 132)
                .is_err()
        );
    }

    #[test]
    fn family_accounts_hold_no_house_and_the_file_is_private() {
        let (dir, accounts) = accounts_with(&["knight", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let houses = HousesStore::load_from_path(dir.path().join("houses.json")).expect("store");
        let error = houses
            .create_house(&accounts, "kid", "Kid Shirts", 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let house = houses
            .create_house(&accounts, "knight", "Knight's Shirts", 100)
            .expect("house");
        // The file rests owner-only, and the house survives a reload.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("houses.json"))
                .expect("houses file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let reloaded = HousesStore::load_from_path(dir.path().join("houses.json")).expect("reload");
        assert_eq!(
            reloaded
                .house(&house.id)
                .expect("look")
                .expect("house")
                .name,
            "Knight's Shirts"
        );
    }
}
