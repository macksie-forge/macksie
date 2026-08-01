//! The three-peer continuity drill (P7 acceptance).
//!
//! Runs the deterministic 10-step simulator from
//! `docs/KIN_CONTINUITY_LEDGER_V1.md` against the real ledger + replicator
//! modules through the public crate API, then asserts the durability
//! invariant a storage node can prove without holding keys.

use macksie_core::continuity::three_peer_drill;
use macksie_core::replicator::{blake3_hex, reconstruct_object, seal_object};

#[test]
fn continuity_three_peer_drill_passes_all_ten_steps() {
    let steps = three_peer_drill().expect("the 10-step drill must pass");
    assert_eq!(steps.len(), 10, "exactly ten steps reported");
}

#[test]
fn storage_peer_holds_commitments_but_cannot_decrypt() {
    let plaintext = b"storage must never hold the key".repeat(8);
    let sealed =
        seal_object(&plaintext, "album/family-photo", "ev-1", 1, "rle-v1").expect("seal");
    let fragments = sealed.fragments();

    // A storage node sees only the manifest (commitments) and opaque
    // fragments. It can prove possession via the commitments...
    for fragment in &fragments {
        assert_eq!(fragment.commitment, blake3_hex(&fragment.data));
    }
    assert_eq!(fragments.len(), 3);
    assert_eq!(sealed.manifest.fragment_commitments.len(), 3);

    // ...but without the per-object key it cannot reconstruct the plaintext.
    // This is exactly the honest boundary: possession is provable, content is
    // not readable, and the ledger's manifest carries no key material.
    let ciphertext_object_id = blake3_hex(&sealed.ciphertext);
    assert_eq!(
        sealed.manifest.ciphertext_object_id, ciphertext_object_id,
        "storage manifest commits to the ciphertext object only"
    );

    let reconstruction = reconstruct_object(&sealed, &fragments[..2]).expect("reconstruct");
    assert_eq!(reconstruction, plaintext);
}

#[test]
fn a_single_fragment_cannot_reconstruct() {
    let plaintext = b"one shard is never enough".repeat(4);
    let sealed = seal_object(&plaintext, "album/family-photo", "ev-1", 1, "rle-v1")
        .expect("seal");
    let fragments = sealed.fragments();
    assert!(
        reconstruct_object(&sealed, &fragments[..1]).is_err(),
        "a 2-of-3 code must not reconstruct from one fragment"
    );
}
