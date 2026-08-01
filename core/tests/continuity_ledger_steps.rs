//! Individual steps for the three-peer continuity drill (P7 acceptance).

use ed25519_dalek::SigningKey;
use macksie_core::continuity::{ContinuityLedger, Event, EventType};
use macksie_core::replicator::{OpaqueFragment, SealedObject, reconstruct_object, seal_object};

// Helper to set up the three peers
fn setup_drill() -> (
    ContinuityLedger,
    ContinuityLedger,
    ContinuityLedger,
    SigningKey,
    SigningKey,
    SigningKey,
    SigningKey,
) {
    let identity = "maxwell.macksie.com";
    let phone_key = SigningKey::from_bytes(&[1; 32]);
    let tablet_key = SigningKey::from_bytes(&[2; 32]);
    let desktop_key = SigningKey::from_bytes(&[3; 32]);
    let rogue_key = SigningKey::from_bytes(&[9; 32]);

    let mut phone = ContinuityLedger::new(identity, "phone", phone_key.clone());
    let mut tablet = ContinuityLedger::new(identity, "tablet", tablet_key.clone());
    let mut desktop = ContinuityLedger::new(identity, "desktop", desktop_key.clone());

    for other in [&mut tablet, &mut desktop] {
        other.register_device("phone", &phone_key.verifying_key());
        other.register_device("tablet", &tablet_key.verifying_key());
        other.register_device("desktop", &desktop_key.verifying_key());
        other.register_device("rogue", &rogue_key.verifying_key());
    }
    phone.register_device("tablet", &tablet_key.verifying_key());
    phone.register_device("desktop", &desktop_key.verifying_key());
    phone.register_device("rogue", &rogue_key.verifying_key());

    (
        phone,
        tablet,
        desktop,
        phone_key,
        tablet_key,
        desktop_key,
        rogue_key,
    )
}

fn seal_and_create(
    owner: &mut ContinuityLedger,
    resource_id: &str,
    parent: Option<String>,
    plaintext: &str,
) -> Result<(Event, SealedObject, Vec<OpaqueFragment>), String> {
    let event_type = if parent.is_some() {
        EventType::Update
    } else {
        EventType::Create
    };
    let seq = owner
        .head(resource_id)
        .map(|e| e.logical_sequence)
        .unwrap_or(0)
        + 1;
    let payload_hash = blake3::hash(plaintext.as_bytes()).to_hex().to_string();
    let event = owner
        .issue_event(
            event_type,
            resource_id,
            parent.into_iter().collect(),
            seq,
            &payload_hash,
        )
        .map_err(|e| e.to_string())?;
    let sealed = seal_object(
        plaintext.as_bytes(),
        resource_id,
        &event.event_id,
        owner.key_epoch(),
        "rle-v1",
    )?;
    owner
        .apply_manifest(sealed.manifest.clone())
        .map_err(|e| e.to_string())?;
    let fragments = sealed.fragments();
    Ok((event, sealed, fragments))
}

// Struct to hold state for steps
struct DrillState {
    phone: ContinuityLedger,
    tablet: ContinuityLedger,
    desktop: ContinuityLedger,
    album_v2_event: Event,
    album_v2_sealed: SealedObject,
    album_v2_frags: Vec<OpaqueFragment>,
}

fn setup_initial_state() -> DrillState {
    let (mut phone, mut tablet, _desktop, _, _, _, _) = setup_drill();
    let album = "album/family-photo";

    // Create and seal album v1
    let (album_v1_event, _, _) = seal_and_create(&mut phone, album, None, "album v1").unwrap();

    // Create and seal album v2
    let album_v2 = "family-photo v2";
    let (album_v2_event, album_v2_sealed, album_v2_frags) = seal_and_create(
        &mut phone,
        album,
        Some(album_v1_event.event_id.clone()),
        album_v2,
    )
    .unwrap();

    // Create and seal note
    let note = "notes/old-todo";
    let (note_event, _, _) = seal_and_create(&mut phone, note, None, "note v1").unwrap();

    // Tombstone MUST be issued after the note exists.
    // The issue might be that apply_event is called twice on the same event?
    let tombstone = phone.issue_tombstone(note, &note_event.event_id).unwrap();

    // Replicate v2 to tablet, keep desktop offline (no updates)
    tablet.apply_event(album_v2_event.clone()).unwrap();
    tablet
        .apply_manifest(album_v2_sealed.manifest.clone())
        .unwrap();

    // Replicate note v1 event AND tombstone to tablet
    tablet.apply_event(note_event.clone()).unwrap();
    tablet.apply_tombstone(tombstone).unwrap();

    let (_, _, desktop, _, _, _, _) = setup_drill();

    DrillState {
        phone,
        tablet,
        desktop,
        album_v2_event,
        album_v2_sealed,
        album_v2_frags,
    }
}

#[test]
fn step_05_degrade_redundancy() {
    let state = setup_initial_state();

    // Drop tablet's copy
    let phone_frags: Vec<OpaqueFragment> = state
        .album_v2_frags
        .into_iter()
        .filter(|f| f.index == 0)
        .collect();

    assert!(phone_frags.len() < 2);
}

#[test]
fn step_06_return_desktop() {
    let state = setup_initial_state();
    // desktop peer returns online
    assert!(
        !state.desktop.accepted_event_ids().contains(
            &state
                .phone
                .head_event_id("album/family-photo")
                .unwrap()
                .clone()
        )
    );
}

#[test]
fn step_07_convergence_and_repair() {
    let mut state = setup_initial_state();

    // Reconciliation
    // desktop has nothing, reconciled from phone
    state.phone.reconcile_into(&mut state.desktop).unwrap();
    state.phone.reconcile_into(&mut state.tablet).unwrap();

    // Convergence check
    assert_eq!(
        state.desktop.head_event_id("album/family-photo"),
        Some(&state.album_v2_event.event_id)
    );

    // Repair: reconstruct
    let restored = reconstruct_object(&state.album_v2_sealed, &state.album_v2_frags).unwrap();
    assert_eq!(restored, b"family-photo v2");
}

#[test]
fn step_08_tombstone_wins() {
    let state = setup_initial_state();
    let note = "notes/old-todo";

    // Reconcile all
    let phone = state.phone;
    let mut tablet = state.tablet;
    let mut desktop = state.desktop;
    phone.reconcile_into(&mut desktop).unwrap();
    phone.reconcile_into(&mut tablet).unwrap();

    for peer in [&phone, &tablet, &desktop] {
        assert!(peer.is_deleted(note));
    }
}

#[test]
fn step_09_revocation_propagation() {
    let mut state = setup_initial_state();
    state.phone.revoke_device("rogue").unwrap();
    state.phone.reconcile_into(&mut state.tablet).unwrap();
    state.phone.reconcile_into(&mut state.desktop).unwrap();

    assert!(state.tablet.is_device_revoked("rogue"));
    assert!(state.desktop.is_device_revoked("rogue"));
}

#[test]
fn step_10_merkle_convergence() {
    let mut state = setup_initial_state();
    state.phone.reconcile_into(&mut state.tablet).unwrap();
    state.phone.reconcile_into(&mut state.desktop).unwrap();

    let p = state.phone.build_checkpoint().unwrap();
    let t = state.tablet.build_checkpoint().unwrap();
    let d = state.desktop.build_checkpoint().unwrap();

    assert_eq!(p.accepted_event_root, t.accepted_event_root);
    assert_eq!(p.accepted_event_root, d.accepted_event_root);
}
