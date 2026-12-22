use super::*;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};

const NOW: u64 = 1_800_000_000;
const WORD: &str = "a long enough passphrase";

struct Device {
    pair: EcdsaKeyPair,
    public: String,
}

fn device() -> Device {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).expect("key");
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
        .expect("pair");
    let public = URL_SAFE_NO_PAD.encode(pair.public_key().as_ref());
    Device { pair, public }
}

fn enter(store: &AccountsStore, device: &Device, now: u64) -> AccountsResult<IssuedSession> {
    let nonce = store.troll_challenge(&device.public, now)?;
    let signature = device
        .pair
        .sign(
            &SystemRandom::new(),
            &decode_b64_lenient(&nonce).expect("nonce"),
        )
        .expect("sign");
    store.troll_enter(
        &device.public,
        &nonce,
        &URL_SAFE_NO_PAD.encode(signature.as_ref()),
        now,
    )
}

fn store() -> (tempfile::TempDir, AccountsStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = load_accounts_store(Some(dir.path())).expect("store");
    (dir, store)
}

#[test]
fn one_troll_per_device_key() {
    let (_dir, store) = store();
    let phone = device();
    let first = enter(&store, &phone, NOW).expect("in");
    assert!(first.troll);
    assert!(first.account_name.starts_with("troll:"));
    assert_eq!(first.display_name, first.account_name);
    let again = enter(&store, &phone, NOW + 60).expect("back");
    assert_eq!(again.account_name, first.account_name);
    let other = enter(&store, &device(), NOW + 61).expect("second computer");
    assert_ne!(other.account_name, first.account_name);
}

#[test]
fn a_nonce_is_spent_once_and_only_its_own_key_may_answer() {
    let (_dir, store) = store();
    let owner = device();
    let thief = device();
    let nonce = store.troll_challenge(&owner.public, NOW).expect("nonce");
    let bytes = decode_b64_lenient(&nonce).expect("bytes");
    let forged = thief.pair.sign(&SystemRandom::new(), &bytes).expect("sign");
    let forged = URL_SAFE_NO_PAD.encode(forged.as_ref());
    assert!(matches!(
        store.troll_enter(&owner.public, &nonce, &forged, NOW),
        Err(AccountsError::Rejected)
    ));
    // The failed try spent the nonce: the right key is too late.
    let right = owner.pair.sign(&SystemRandom::new(), &bytes).expect("sign");
    assert!(
        store
            .troll_enter(
                &owner.public,
                &nonce,
                &URL_SAFE_NO_PAD.encode(right.as_ref()),
                NOW
            )
            .is_err()
    );
}

#[test]
fn new_trolls_are_capped_each_day() {
    let (_dir, store) = store();
    let first = device();
    enter(&store, &first, NOW).expect("in");
    for _ in 1..MAX_NEW_TROLLS_PER_DAY {
        enter(&store, &device(), NOW).expect("under the cap");
    }
    assert!(matches!(
        enter(&store, &device(), NOW),
        Err(AccountsError::Throttled { .. })
    ));
    // A troll already made still gets in, and tomorrow is open.
    enter(&store, &first, NOW).expect("the same troll returns");
    enter(&store, &device(), NOW + 24 * 60 * 60 + 1).expect("a new day");
}

#[test]
fn saving_takes_a_name_and_a_password_and_keeps_the_key_and_everything_on_it() {
    let (dir, store) = store();
    let phone = device();
    let troll = enter(&store, &phone, NOW).expect("in");
    let key = troll.account_name.clone();
    store.set_tongue(&key, "fr", NOW).expect("tongue");
    store
        .set_pins(
            &key,
            [(7_u32, "com.example.maps".to_string())]
                .into_iter()
                .collect(),
            NOW,
        )
        .expect("pins");
    let pins = store.pins(&key);

    assert_eq!(
        store
            .save_troll(&key, "  Bramble ", WORD, NOW)
            .expect("saved"),
        "bramble"
    );

    assert_eq!(store.display_name(&key), "bramble");
    assert!(!store.is_unsaved_troll(&key));
    assert!(
        !store.is_troll_state(&key),
        "a saved troll may hold a number"
    );
    assert_eq!(store.tongue(&key), Some(Some("fr".to_string())));
    assert_eq!(store.pins(&key), pins);
    // The session from before the save still stands.
    assert_eq!(
        store
            .authenticate_access(&troll.access_token, NOW + 1)
            .map(|s| s.0),
        Some(key.clone())
    );
    // It survives a restart, and signs in by the saved name.
    drop(store);
    let store = load_accounts_store(Some(dir.path())).expect("reload");
    let session = store
        .login("Bramble", WORD, "test", NOW + 2)
        .expect("login by name");
    assert_eq!(session.account_name, key);
    assert_eq!(session.display_name, "bramble");
    assert!(!session.troll);
    // No email was asked for and none is kept.
    let raw = crate::state_seal::read_to_string(&store.path).expect("snapshot");
    assert!(!raw.contains(WORD), "no plain password at rest");
    // The device key alone no longer opens a saved account.
    assert!(matches!(
        enter(&store, &phone, NOW + 3),
        Err(AccountsError::Forbidden(_))
    ));
}

#[test]
fn a_save_refuses_weak_or_taken_names_and_weak_passwords_and_changes_nothing() {
    let (_dir, store) = store();
    store.seed_account("sir-real", NOW).expect("seed");
    let key = enter(&store, &device(), NOW).expect("in").account_name;
    for name in [
        "sir-real",
        "knight",
        "dame",
        "maxwell",
        "two words",
        "x",
        "troll:moth",
    ] {
        assert!(store.save_troll(&key, name, WORD, NOW).is_err(), "{name}");
    }
    assert!(store.save_troll(&key, "bramble", "short", NOW).is_err());
    assert!(store.is_unsaved_troll(&key));

    store.save_troll(&key, "bramble", WORD, NOW).expect("saved");
    assert!(
        store.save_troll(&key, "other", WORD, NOW).is_err(),
        "once only"
    );
    // The saved name is spoken for everywhere a name is given out.
    assert!(!store.seed_account("bramble", NOW).expect("seed answers"));
    let second = enter(&store, &device(), NOW).expect("second").account_name;
    assert!(store.save_troll(&second, "bramble", WORD, NOW).is_err());
}

#[test]
fn guesses_at_a_saved_name_meet_the_same_throttle() {
    let (_dir, store) = store();
    let key = enter(&store, &device(), NOW).expect("in").account_name;
    store.save_troll(&key, "bramble", WORD, NOW).expect("saved");
    for _ in 0..FREE_FAILURES {
        assert!(matches!(
            store.login("bramble", "wrong wrong wrong", "test", NOW),
            Err(AccountsError::Rejected)
        ));
    }
    assert!(matches!(
        store.login("bramble", WORD, "test", NOW),
        Err(AccountsError::Throttled { .. })
    ));
    assert!(matches!(
        store.login(&key, WORD, "test", NOW),
        Err(AccountsError::Throttled { .. })
    ));
}

#[test]
fn a_troll_and_a_saved_troll_hold_no_invites() {
    let (_dir, store) = store();
    let key = enter(&store, &device(), NOW).expect("in").account_name;
    assert_eq!(store.invite_counts(&key), Some((0, Some(0))));
    assert!(store.issue_invite(&key, "friend", NOW).is_err());
    store.save_troll(&key, "bramble", WORD, NOW).expect("saved");
    assert_eq!(store.invite_counts(&key), Some((0, Some(0))));
    assert!(store.issue_invite(&key, "friend", NOW).is_err());
}
