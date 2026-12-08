//! Run #8 Lane C — planner node-to-node sync, store-level proofs
//! that do not need the wire: the account->identity mapping, old
//! planner files loading with zero stamps, owner-filtered slices,
//! and a forged slice refused by the merge. The handle_pull-level
//! proofs (signed pull -> merge, tombstone non-resurrection,
//! habit-day union, completion last-writer-wins) live in
//! `core/src/sync.rs` unit tests, where the private signing
//! helper is reachable. Lab names only; temp files only.

use macksie_core::planner::{
    PlannerSlice, PlannerStore, PlannerTombstone, planner_owner_for_identity,
};
use tempfile::TempDir;

fn store(dir: &TempDir, name: &str) -> PlannerStore {
    PlannerStore::load_from_path(dir.path().join(name)).expect("planner store")
}

#[test]
fn identity_maps_to_first_dns_label_lowercased() {
    assert_eq!(
        planner_owner_for_identity("labmember.test"),
        Some("labmember".to_string())
    );
    assert_eq!(
        planner_owner_for_identity("LabMember.Example.COM"),
        Some("labmember".to_string())
    );
    assert_eq!(
        planner_owner_for_identity("labmember"),
        Some("labmember".to_string())
    );
    assert_eq!(planner_owner_for_identity(""), None);
    assert_eq!(planner_owner_for_identity(".test"), None);
}

#[test]
fn old_planner_file_without_stamps_or_tombstones_loads_with_zero() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("planner.json");
    // A planner.json as written before run #8: no updated_at on
    // the records, no tombstones field at all.
    std::fs::write(
        &path,
        r#"{
  "lists": [
    {"id": "list-1", "owner": "labmember", "name": "Bills", "kind": "list", "created_at": 100}
  ],
  "items": [
    {"id": "item-1", "list_id": "list-1", "words": "pay rent", "created_at": 100}
  ],
  "day_anchors": []
}
"#,
    )
    .expect("write old planner file");
    let planner = PlannerStore::load_from_path(path).expect("old file loads");
    let lists = planner.lists_for("labmember", "2026-01-05").expect("lists");
    assert_eq!(lists.len(), 1);
    assert_eq!(
        lists[0].0.updated_at, 0,
        "unstamped records load with updated_at 0"
    );
    let items = planner.items_of("list-1").expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].updated_at, 0);
    // Coordinator's amendment to the brief's serving rule: a
    // FIRST sync (watermark 0) serves the full standing state,
    // so pre-stamp records (updated_at 0) DO travel then —
    // otherwise a member's existing lists would be stranded on
    // the old node until each happened to be edited. Later,
    // incremental pulls stay strict (`updated_at > since`).
    // The dedicated first-sync test below pins the merge side.
    let slice = planner.slice_for_owner("labmember", 0).expect("slice");
    assert_eq!(slice.lists.len(), 1);
    assert_eq!(slice.items.len(), 1);
    assert!(slice.tombstones.is_empty());
    let later = planner
        .slice_for_owner("labmember", 5)
        .expect("later slice");
    assert!(later.lists.is_empty());
    assert!(later.items.is_empty());
}

#[test]
fn store_level_merge_moves_data_and_refuses_other_members() {
    let dir_a = TempDir::new().expect("tempdir a");
    let dir_b = TempDir::new().expect("tempdir b");
    let a = store(&dir_a, "a.json");
    let b = store(&dir_b, "b.json");

    let list = a
        .create_list("labmember", "Bills", "list", 1000)
        .expect("list");
    a.add_item("labmember", &list.id, "pay rent", None, None, None, 1000)
        .expect("item");
    let other = a
        .create_list("othermember", "Secrets", "list", 1000)
        .expect("other list");
    a.add_item(
        "othermember",
        &other.id,
        "not yours",
        None,
        None,
        None,
        1000,
    )
    .expect("other item");

    // slice_for_owner serves only the mapped owner's entries.
    let slice = a.slice_for_owner("labmember", 0).expect("slice");
    assert_eq!(slice.lists.len(), 1);
    assert_eq!(slice.items.len(), 1);
    b.merge_slice(slice, "labmember.test").expect("merge");
    assert_eq!(
        b.lists_for("labmember", "2026-01-05").expect("lists").len(),
        1
    );
    assert!(
        b.lists_for("othermember", "2026-01-05")
            .expect("lists")
            .is_empty()
    );

    // A slice addressed to a different identity merges nothing
    // for labmember: merging labmember's slice under
    // othermember's identity only accepts othermember entries
    // (of which the slice has none, by construction).
    let dir_c = TempDir::new().expect("tempdir c");
    let c = store(&dir_c, "c.json");
    let slice = a.slice_for_owner("labmember", 0).expect("slice");
    c.merge_slice(slice, "othermember.test")
        .expect("merge wrong identity");
    assert!(
        c.lists_for("labmember", "2026-01-05")
            .expect("lists")
            .is_empty()
    );
    assert!(
        c.lists_for("othermember", "2026-01-05")
            .expect("lists")
            .is_empty()
    );
}

#[test]
fn tombstone_only_slice_deletes_and_records() {
    let dir_a = TempDir::new().expect("tempdir a");
    let dir_b = TempDir::new().expect("tempdir b");
    let a = store(&dir_a, "a.json");
    let b = store(&dir_b, "b.json");
    let list = a
        .create_list("labmember", "Bills", "list", 1000)
        .expect("list");
    let item = a
        .add_item("labmember", &list.id, "pay rent", None, None, None, 1000)
        .expect("item");
    b.merge_slice(
        a.slice_for_owner("labmember", 0).expect("slice"),
        "labmember.test",
    )
    .expect("merge");
    a.remove_item("labmember", &item.id, 6000).expect("remove");

    // Even a hand-carried tombstone-only slice deletes B's copy
    // and is recorded, so B's own serving now carries it onward.
    let tombstones_only = PlannerSlice {
        lists: Vec::new(),
        items: Vec::new(),
        tombstones: vec![PlannerTombstone {
            id: item.id.clone(),
            owner: "labmember".to_string(),
            list_id: list.id.clone(),
            deleted_at: 6000,
        }],
    };
    b.merge_slice(tombstones_only, "labmember.test")
        .expect("merge tombstone");
    assert!(b.items_of(&list.id).expect("items").is_empty());
    let onward = b.slice_for_owner("labmember", 0).expect("onward slice");
    assert_eq!(onward.tombstones.len(), 1);
    assert_eq!(onward.tombstones[0].deleted_at, 6000);
}

#[test]
fn first_sync_serves_legacy_unstamped_state_and_it_merges() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("planner.json");
    std::fs::write(
        &path,
        r#"{
  "lists": [
    {"id": "list-1", "owner": "labmember", "name": "Bills", "kind": "list", "created_at": 100}
  ],
  "items": [
    {"id": "item-1", "list_id": "list-1", "words": "pay rent", "created_at": 100}
  ],
  "day_anchors": []
}
"#,
    )
    .expect("write old planner file");
    let a = PlannerStore::load_from_path(path).expect("old file loads");

    // First sync (watermark 0): the legacy list and item travel.
    let slice = a.slice_for_owner("labmember", 0).expect("first slice");
    assert_eq!(slice.lists.len(), 1, "legacy list serves on first sync");
    assert_eq!(slice.items.len(), 1, "legacy item serves on first sync");

    // Incremental pull (watermark 5): unstamped records do not re-serve.
    let later = a.slice_for_owner("labmember", 5).expect("later slice");
    assert!(later.lists.is_empty() && later.items.is_empty());

    // And the first-sync slice lands on a fresh node.
    let b = store(&dir, "b.json");
    b.merge_slice(slice, "labmember.test")
        .expect("merge first slice");
    let lists = b.lists_for("labmember", "2026-01-05").expect("b lists");
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].0.name, "Bills");
    let items = b.items_of("list-1").expect("b items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].words, "pay rent");
}
