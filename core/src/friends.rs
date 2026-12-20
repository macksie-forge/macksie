//! FRIENDS in the family version (KIDS-MODE.md §3, founder-canon):
//! a connection stands only between two kid accounts, and it
//! stands only when a linked parent on EACH side has said yes.
//! Kin need no friendship — the family circle (`AccountsStore::
//! family_circle`, from item (g)) already holds them, and a
//! request between kin refuses plainly rather than duplicating
//! the circle.
//!
//! The narrowing rule (§9.3) holds here as everywhere in the
//! family version: a linked parent of either side may END a
//! pending or standing connection instantly, alone. Kids ask
//! and wait; parents approve and end. A kid cannot end a
//! connection — the parents hold the narrowing.
//!
//! Storage follows the houses idiom: the connections rest in
//! `friends.json` in the state dir (0600, tmp+rename through
//! the atomic private-file helper).
//!
//! This module also holds the one contact question the family
//! version asks everywhere (`contact_allowed`): a kid's whole
//! world is their family circle plus their approved friends,
//! and a grown-up who is not a linked parent has no channel to
//! a kid at all. Talk and the kingdom mail ask it here, in one
//! shape, so the rule cannot drift between rooms.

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

pub const FRIENDS_FILE: &str = "friends.json";

/// The no-oracle answer for a friend connection: it does not
/// stand, or it does not stand for the caller. One answer, so
/// the road is never an oracle for other children's friendships.
pub const NO_SUCH_FRIENDSHIP: &str = "No such friend request.";

/// The plain sentence Talk and mail answer with when a member
/// tries to reach a kid outside the kid's whole world, or a kid
/// tries to reach outside their own world (§3: no channel).
pub const CONTACT_WORDS: &str =
    "You two are not connected in the family version, so this is not available.";

/// The two sides' approvals: one bool per side, and the name of
/// the linked parent whose hand set it. Any ONE linked parent's
/// approval counts for that side (§3); the name rides along
/// because the parent dashboard names who approved (§1.2).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SideApprovals {
    pub a_side: bool,
    pub b_side: bool,
    #[serde(default)]
    pub a_side_by: Option<String>,
    #[serde(default)]
    pub b_side_by: Option<String>,
}

/// A friend connection's state, in plain words.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FriendState {
    Pending,
    Friends,
    Ended,
}

impl FriendState {
    pub fn as_str(&self) -> &'static str {
        match self {
            FriendState::Pending => "pending",
            FriendState::Friends => "friends",
            FriendState::Ended => "ended",
        }
    }
}

/// One connection between two kid accounts (§3): `a` is the
/// child who asked, `b` the child who was asked, and
/// `requested_by` names the asking child again in the record's
/// own words, as the founder's shape names it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FriendConnection {
    pub id: String,
    pub a: String,
    pub b: String,
    pub requested_by: String,
    #[serde(default)]
    pub approvals: SideApprovals,
    pub state: FriendState,
    pub created_at: u64,
    #[serde(default)]
    pub decided_at: Option<u64>,
}

impl FriendConnection {
    /// The other child, from one side's seat: `None` when the
    /// named child is not part of this connection.
    pub fn other(&self, name: &str) -> Option<&str> {
        if self.a == name {
            Some(&self.b)
        } else if self.b == name {
            Some(&self.a)
        } else {
            None
        }
    }

    pub fn involves(&self, name: &str) -> bool {
        self.a == name || self.b == name
    }
}

/// A connection as the roads show it.
pub fn connection_json(connection: &FriendConnection) -> Value {
    json!({
        "id": connection.id,
        "a": connection.a,
        "b": connection.b,
        "requested_by": connection.requested_by,
        "approvals": {
            "a_side": connection.approvals.a_side,
            "b_side": connection.approvals.b_side,
            "a_side_by": connection.approvals.a_side_by,
            "b_side_by": connection.approvals.b_side_by,
        },
        "state": connection.state.as_str(),
        "created_at": connection.created_at,
        "decided_at": connection.decided_at,
    })
}

/// The child's linked parents, as the accounts store reads
/// them: the names on the child's own family link. Empty for a
/// member with no link.
pub fn linked_parents_of(accounts: &AccountsStore, child: &str) -> Vec<String> {
    accounts
        .family_view(child)
        .and_then(|view| view.own_link)
        .map(|link| {
            link.linked_parents
                .iter()
                .map(|p| p.parent.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Whether `parent` is a linked parent of `child`.
pub fn is_linked_parent(accounts: &AccountsStore, parent: &str, child: &str) -> bool {
    let parent = parent.trim().to_lowercase();
    linked_parents_of(accounts, child)
        .iter()
        .any(|held| held == &parent)
}

/// Whether the two accounts stand as kin: each in the other's
/// family circle, as the circle is built — a linked parent and
/// their child, siblings under one roof, and the parents who
/// share a child. One side's reading is enough: the circle is
/// built symmetrically from the same links.
pub fn are_kin(accounts: &AccountsStore, a: &str, b: &str) -> bool {
    accounts.family_circle(a).iter().any(|held| held == b)
        || accounts.family_circle(b).iter().any(|held| held == a)
}

/// The contact question of the family version (§3), asked by
/// Talk and by the kingdom mail in this one shape:
///
/// - When neither side is a family account, the grown-up
///   world's ordinary road stands and this asks nothing.
/// - When either side is a family account, the road stands
///   only when the other side is inside the kid's whole world:
///   their family circle (kin and linked parents, from item
///   (g)) plus their approved friends. Both kids of a pair are
///   asked in turn, so a friendship must stand for each of
///   them — by construction it stands for both or neither.
/// - A grown-up who is not a linked parent is in no kid's
///   circle and holds no kid friendship, so no road stands:
///   the kingdom's hardest contact rule, with no override.
pub fn contact_allowed(accounts: &AccountsStore, friends: &FriendsStore, a: &str, b: &str) -> bool {
    let a = a.trim().to_lowercase();
    let b = b.trim().to_lowercase();
    if a == b {
        return false;
    }
    for (kid, other) in [(&a, &b), (&b, &a)] {
        if accounts.is_family(kid) {
            let in_circle = accounts.family_circle(kid).iter().any(|held| held == other);
            let in_friends = friends
                .friends_of(kid)
                .map(|list| list.iter().any(|held| held == other))
                .unwrap_or(false);
            if !in_circle && !in_friends {
                return false;
            }
        }
    }
    true
}

#[derive(Default, Deserialize, Serialize)]
struct FriendsData {
    #[serde(default)]
    connections: Vec<FriendConnection>,
}

/// File-backed store for the friend connections: one snapshot
/// file, in the houses idiom.
pub struct FriendsStore {
    path: PathBuf,
    inner: Mutex<FriendsData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

pub fn load_friends_store(base_dir: Option<&Path>) -> AppResult<FriendsStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    FriendsStore::load_from_path(dir.join(FRIENDS_FILE))
}

impl FriendsStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: FriendsData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the friends store: {error}"))?
        } else {
            FriendsData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &FriendsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the friends store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Ask for a friend (§3): the caller is a kid, the other is
    /// another kid, the two are not kin (kin are already
    /// family), and no pending or standing connection already
    /// holds the pair. The request is born pending, with no
    /// side approved.
    pub fn request(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        other: &str,
        now: u64,
    ) -> AppResult<FriendConnection> {
        let caller = normalize(caller);
        let other = normalize(other);
        if !accounts.is_family(&caller) {
            return Err("Only a child in the family version can ask for a friend.".to_string());
        }
        if other == caller {
            return Err("A child cannot ask to be their own friend.".to_string());
        }
        if !accounts.member_exists(&other) || !accounts.is_family(&other) {
            return Err(
                "Friends in the family version are other children in the family version."
                    .to_string(),
            );
        }
        if are_kin(accounts, &caller, &other) {
            return Err("You are already family. Family needs no friend request.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        if let Some(standing) = data.connections.iter().find(|connection| {
            connection.state != FriendState::Ended
                && connection.involves(&caller)
                && connection.involves(&other)
        }) {
            return Err(match standing.state {
                FriendState::Friends => "You two are already friends.".to_string(),
                _ => "A friend request between you two already stands.".to_string(),
            });
        }
        let connection = FriendConnection {
            id: Uuid::new_v4().to_string(),
            a: caller.clone(),
            b: other,
            requested_by: caller,
            approvals: SideApprovals::default(),
            state: FriendState::Pending,
            created_at: now,
            decided_at: None,
        };
        data.connections.push(connection.clone());
        self.save(&data)?;
        Ok(connection)
    }

    /// A linked parent says yes for their child's side (§3).
    /// A parent linked to both children says yes for both
    /// sides with one hand. A caller linked to neither side
    /// learns nothing: the no-oracle answer. When both sides
    /// stand, the connection stands as friends.
    pub fn approve(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        now: u64,
    ) -> AppResult<FriendConnection> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        let connection = data
            .connections
            .iter_mut()
            .find(|connection| connection.id == id)
            .ok_or_else(|| NO_SUCH_FRIENDSHIP.to_string())?;
        let a_side = is_linked_parent(accounts, &caller, &connection.a);
        let b_side = is_linked_parent(accounts, &caller, &connection.b);
        if !a_side && !b_side {
            return Err(NO_SUCH_FRIENDSHIP.to_string());
        }
        match connection.state {
            FriendState::Ended => {
                return Err("That friendship has ended.".to_string());
            }
            FriendState::Friends => {
                return Err("You two are already friends.".to_string());
            }
            FriendState::Pending => {}
        }
        if a_side {
            connection.approvals.a_side = true;
            connection.approvals.a_side_by = Some(caller.clone());
        }
        if b_side {
            connection.approvals.b_side = true;
            connection.approvals.b_side_by = Some(caller.clone());
        }
        if connection.approvals.a_side && connection.approvals.b_side {
            connection.state = FriendState::Friends;
            connection.decided_at = Some(now);
        }
        let connection = connection.clone();
        self.save(&data)?;
        Ok(connection)
    }

    /// End a pending or standing connection (§3, §9.3): a
    /// linked parent of either side, instantly, alone — the
    /// narrowing never waits for agreement. Anyone else learns
    /// nothing. Kids cannot end a connection; the parents hold
    /// the narrowing.
    pub fn end(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        now: u64,
    ) -> AppResult<FriendConnection> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        let connection = data
            .connections
            .iter_mut()
            .find(|connection| connection.id == id)
            .ok_or_else(|| NO_SUCH_FRIENDSHIP.to_string())?;
        if !is_linked_parent(accounts, &caller, &connection.a)
            && !is_linked_parent(accounts, &caller, &connection.b)
        {
            return Err(NO_SUCH_FRIENDSHIP.to_string());
        }
        if connection.state == FriendState::Ended {
            return Err("That friendship has already ended.".to_string());
        }
        connection.state = FriendState::Ended;
        connection.decided_at = Some(now);
        let connection = connection.clone();
        self.save(&data)?;
        Ok(connection)
    }

    /// One connection by its id, with no seat asked.
    pub fn connection(&self, id: &str) -> AppResult<Option<FriendConnection>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        Ok(data
            .connections
            .iter()
            .find(|connection| connection.id == id)
            .cloned())
    }

    /// Every connection that names this child, oldest first,
    /// in every state.
    pub fn connections_for(&self, kid: &str) -> AppResult<Vec<FriendConnection>> {
        let kid = normalize(kid);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        Ok(data
            .connections
            .iter()
            .filter(|connection| connection.involves(&kid))
            .cloned()
            .collect())
    }

    /// The child's standing friends: the other child's name for
    /// every connection in the friends state.
    pub fn friends_of(&self, kid: &str) -> AppResult<Vec<String>> {
        let kid = normalize(kid);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        Ok(data
            .connections
            .iter()
            .filter(|connection| {
                connection.state == FriendState::Friends && connection.involves(&kid)
            })
            .filter_map(|connection| connection.other(&kid).map(str::to_string))
            .collect())
    }

    /// Every pending connection that names one of these
    /// children: a linked parent's approvals queue (§1.2).
    pub fn pending_for_children(&self, children: &[String]) -> AppResult<Vec<FriendConnection>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Friends lock failed".to_string())?;
        Ok(data
            .connections
            .iter()
            .filter(|connection| {
                connection.state == FriendState::Pending
                    && children.iter().any(|child| connection.involves(child))
            })
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    /// Two households on the real bring-in road: parent A with
    /// kid A, parent B with kid B, and an unrelated adult. The
    /// parents are activated first — only a member who has
    /// entered may bring a child in.
    fn households() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let accounts = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        let now = 1_800_500_000;
        for name in ["parenta", "parentb", "adult"] {
            accounts.seed_account(name, now).expect("seed");
            let code = accounts.issue_code(name, now).expect("issue code");
            let ticket = accounts.begin_activation(name, &code, now).expect("ticket");
            let pubkey =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
            accounts
                .complete_activation(
                    &ticket,
                    "correct horse battery",
                    &format!("{name}@example.com"),
                    &pubkey,
                    None,
                    now,
                )
                .expect("activate");
        }
        accounts
            .bring_in_child("parenta", "kida", 2019, true, now)
            .expect("bring in a");
        accounts
            .bring_in_child("parentb", "kidb", 2020, true, now)
            .expect("bring in b");
        (dir, accounts)
    }

    fn store() -> (tempfile::TempDir, FriendsStore) {
        let dir = tempdir().expect("tempdir");
        let store = FriendsStore::load_from_path(dir.path().join("friends.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn the_full_friend_road_two_sides_then_friends() {
        let (_adir, accounts) = households();
        let (_dir, friends) = store();
        let connection = friends
            .request(&accounts, "kida", "kidb", 200)
            .expect("request");
        assert_eq!(connection.state, FriendState::Pending);
        assert!(!connection.approvals.a_side && !connection.approvals.b_side);
        // One side says yes: not yet friends.
        let connection = friends
            .approve(&accounts, "parenta", &connection.id, 210)
            .expect("approve a");
        assert_eq!(connection.state, FriendState::Pending);
        assert!(connection.approvals.a_side);
        assert_eq!(connection.approvals.a_side_by.as_deref(), Some("parenta"));
        assert!(friends.friends_of("kida").expect("friends").is_empty());
        // The other side says yes: friends, with the time kept.
        let connection = friends
            .approve(&accounts, "parentb", &connection.id, 220)
            .expect("approve b");
        assert_eq!(connection.state, FriendState::Friends);
        assert_eq!(connection.decided_at, Some(220));
        assert_eq!(
            friends.friends_of("kida").expect("friends"),
            vec!["kidb".to_string()]
        );
        assert_eq!(
            friends.friends_of("kidb").expect("friends"),
            vec!["kida".to_string()]
        );
        // A second request between friends refuses plainly.
        assert!(friends.request(&accounts, "kidb", "kida", 230).is_err());
    }

    #[test]
    fn request_refusals_kin_adult_self_and_stranger_parent() {
        let (_adir, accounts) = households();
        let (_dir, friends) = store();
        // An adult cannot ask, and a kid cannot ask an adult.
        assert!(friends.request(&accounts, "adult", "kida", 200).is_err());
        let error = friends
            .request(&accounts, "kida", "adult", 200)
            .unwrap_err();
        assert!(error.contains("other children"), "{error}");
        // Not oneself, and not a name in the wind.
        assert!(friends.request(&accounts, "kida", "kida", 200).is_err());
        assert!(friends.request(&accounts, "kida", "ghost", 200).is_err());
        // Kin need no friendship: a parent is not a kid, so use
        // two siblings under one parent for the kin refusal.
        accounts
            .bring_in_child("parenta", "kidc", 2021, true, 1_800_500_000)
            .expect("bring in c");
        let error = friends.request(&accounts, "kida", "kidc", 200).unwrap_err();
        assert!(error.contains("already family"), "{error}");
        // A parent linked to neither side learns nothing.
        let connection = friends
            .request(&accounts, "kida", "kidb", 200)
            .expect("request");
        let error = friends
            .approve(&accounts, "adult", &connection.id, 210)
            .unwrap_err();
        assert_eq!(error, NO_SUCH_FRIENDSHIP);
        let error = friends
            .end(&accounts, "adult", &connection.id, 210)
            .unwrap_err();
        assert_eq!(error, NO_SUCH_FRIENDSHIP);
        // A kid cannot approve or end: the parents hold both.
        assert!(
            friends
                .approve(&accounts, "kida", &connection.id, 210)
                .is_err()
        );
        assert!(friends.end(&accounts, "kida", &connection.id, 210).is_err());
    }

    #[test]
    fn one_parent_ends_instantly_alone() {
        let (_adir, accounts) = households();
        let (_dir, friends) = store();
        let connection = friends
            .request(&accounts, "kida", "kidb", 200)
            .expect("request");
        // End while still pending, by one side's parent alone.
        let ended = friends
            .end(&accounts, "parentb", &connection.id, 205)
            .expect("end pending");
        assert_eq!(ended.state, FriendState::Ended);
        // And a standing friendship ends the same way.
        let connection = friends
            .request(&accounts, "kida", "kidb", 210)
            .expect("request again");
        friends
            .approve(&accounts, "parenta", &connection.id, 211)
            .expect("a");
        friends
            .approve(&accounts, "parentb", &connection.id, 212)
            .expect("b");
        let ended = friends
            .end(&accounts, "parenta", &connection.id, 220)
            .expect("end standing");
        assert_eq!(ended.state, FriendState::Ended);
        assert!(friends.friends_of("kida").expect("friends").is_empty());
        // Ending twice refuses plainly; a new request may stand.
        assert!(
            friends
                .end(&accounts, "parenta", &connection.id, 221)
                .is_err()
        );
        assert!(friends.request(&accounts, "kidb", "kida", 230).is_ok());
    }

    #[test]
    fn contact_allowed_reads_the_whole_world() {
        let (_adir, accounts) = households();
        let (_dir, friends) = store();
        // Grown-ups among themselves: the ordinary road stands.
        assert!(contact_allowed(&accounts, &friends, "parenta", "adult"));
        // A linked parent reaches their own child; kin reach kin.
        assert!(contact_allowed(&accounts, &friends, "parenta", "kida"));
        assert!(contact_allowed(&accounts, &friends, "kida", "parenta"));
        // An unrelated adult has no channel to a kid.
        assert!(!contact_allowed(&accounts, &friends, "adult", "kida"));
        assert!(!contact_allowed(&accounts, &friends, "kida", "adult"));
        // The other household's parent has no channel either.
        assert!(!contact_allowed(&accounts, &friends, "parentb", "kida"));
        // Two kids who are not friends yet: no road.
        assert!(!contact_allowed(&accounts, &friends, "kida", "kidb"));
        // Friends: the road stands, both ways.
        let connection = friends
            .request(&accounts, "kida", "kidb", 200)
            .expect("request");
        friends
            .approve(&accounts, "parenta", &connection.id, 201)
            .expect("a");
        friends
            .approve(&accounts, "parentb", &connection.id, 202)
            .expect("b");
        assert!(contact_allowed(&accounts, &friends, "kida", "kidb"));
        assert!(contact_allowed(&accounts, &friends, "kidb", "kida"));
        // Ended: the road closes again.
        friends
            .end(&accounts, "parenta", &connection.id, 210)
            .expect("end");
        assert!(!contact_allowed(&accounts, &friends, "kida", "kidb"));
    }

    #[test]
    fn the_file_is_private_and_the_connections_survive_a_reload() {
        let (_adir, accounts) = households();
        let (dir, friends) = store();
        let connection = friends
            .request(&accounts, "kida", "kidb", 200)
            .expect("request");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("friends.json"))
                .expect("friends file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let reloaded =
            FriendsStore::load_from_path(dir.path().join("friends.json")).expect("reload");
        let held = reloaded
            .connection(&connection.id)
            .expect("look")
            .expect("connection");
        assert_eq!(held, connection);
        assert_eq!(
            reloaded
                .pending_for_children(&["kida".to_string()])
                .expect("queue")
                .len(),
            1
        );
    }
}
