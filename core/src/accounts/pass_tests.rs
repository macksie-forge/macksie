use super::*;

const NOW: u64 = 1_800_000_000;
const WORD: &str = "a long enough passphrase";
const KEY: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

fn store_with_member() -> (tempfile::TempDir, AccountsStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = load_accounts_store(Some(dir.path())).expect("store");
    store.seed_account("ann", NOW).expect("seed");
    let code = store.issue_code("ann", NOW).expect("code");
    let ticket = store.begin_activation("ann", &code, NOW).expect("ticket");
    store
        .complete_activation(&ticket, WORD, "ann@example.com", KEY, None, NOW)
        .expect("ann is in");
    (dir, store)
}

fn invite(store: &AccountsStore, friend: &str) -> Pass {
    let issued = store.issue_invite("ann", friend, NOW).expect("invite");
    store
        .pass_for(friend, &issued.code, "door.example:443")
        .expect("pass")
}

fn status(store: &AccountsStore, seat: &str, now: u64) -> Option<&'static str> {
    store
        .passes(Some("ann"), now)
        .into_iter()
        .find(|row| row.seat == seat)
        .map(|row| row.status)
}

#[test]
fn a_pass_opens_its_seat_once() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    assert_eq!(
        (pass.v, pass.kind.as_str(), pass.issuer.as_str()),
        (1, "member", "ann")
    );
    assert_eq!(pass.expires, NOW + CODE_TTL_SECONDS);
    assert_eq!(status(&store, "bo", NOW), Some("waiting"));
    let ticket = store
        .begin_activation("bo", &pass.secret, NOW)
        .expect("opens");
    assert_eq!(status(&store, "bo", NOW), Some("opened"));
    assert!(matches!(
        store.begin_activation("bo", &pass.secret, NOW),
        Err(AccountsError::Rejected)
    ));
    store
        .complete_activation(&ticket, WORD, "bo@example.com", KEY, None, NOW)
        .expect("in");
    assert_eq!(status(&store, "bo", NOW), Some("used"));
}

#[test]
fn a_pass_expires() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    assert_eq!(status(&store, "bo", pass.expires), Some("expired"));
    assert!(
        store
            .begin_activation("bo", &pass.secret, pass.expires)
            .is_err()
    );
}

#[test]
fn the_secret_is_never_written_down_and_the_list_never_carries_it() {
    let (dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    let short = store
        .add_short_code(&pass.pass_id, Some("ann"), NOW)
        .expect("short");
    let raw = crate::state_seal::read_to_string(dir.path().join(ACCOUNTS_FILE))
        .or_else(|_| crate::state_seal::read_to_string(&store.path))
        .expect("snapshot");
    let listed = serde_json::to_string(&store.passes(None, NOW)).expect("list");
    for secret in [
        pass.secret.as_str(),
        short.as_str(),
        &short.replace('-', ""),
    ] {
        assert!(!raw.contains(secret));
        assert!(!listed.contains(secret));
    }
}

#[test]
fn a_pass_throttles_like_any_code() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    for _ in 0..FREE_FAILURES {
        assert!(matches!(
            store.begin_activation("bo", "a wrong secret altogether, long", NOW),
            Err(AccountsError::Rejected)
        ));
    }
    assert!(matches!(
        store.begin_activation("bo", &pass.secret, NOW),
        Err(AccountsError::Throttled { .. })
    ));
}

#[test]
fn sending_again_kills_the_old_file_and_spends_no_second_invite() {
    let (_dir, store) = store_with_member();
    let old = invite(&store, "bo");
    let opened = store
        .begin_activation("bo", &old.secret, NOW)
        .expect("opened");
    let new = store
        .reissue_pass(&old.pass_id, Some("ann"), "", NOW)
        .expect("again");
    assert_ne!(new.secret, old.secret);
    assert_ne!(new.pass_id, old.pass_id);
    assert!(store.begin_activation("bo", &old.secret, NOW).is_err());
    // The half-finished opening of the old file is dead too.
    assert!(
        store
            .complete_activation(&opened, WORD, "bo@example.com", KEY, None, NOW)
            .is_err()
    );
    assert_eq!(store.invite_counts("ann"), Some((1, Some(2))));
    store
        .begin_activation("bo", &new.secret, NOW)
        .expect("new one opens");
}

#[test]
fn taking_back_frees_the_name_and_the_invite() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    assert!(
        store
            .revoke_pass(&pass.pass_id, Some("stranger"), NOW)
            .is_err()
    );
    store
        .revoke_pass(&pass.pass_id, Some("ann"), NOW)
        .expect("taken back");
    assert!(store.begin_activation("bo", &pass.secret, NOW).is_err());
    assert!(!store.member_exists("bo"));
    assert_eq!(store.invite_counts("ann"), Some((0, Some(3))));
}

#[test]
fn a_founder_seeded_seat_survives_taking_its_pass_back() {
    let (_dir, store) = store_with_member();
    store.seed_account("sir-test", NOW).expect("seed");
    store.mark_founding("sir-test", NOW).expect("founding");
    let pass = store.issue_pass("sir-test", None, "", NOW).expect("pass");
    assert_eq!(pass.kind, "persona");
    assert_eq!(pass.expires, NOW + PERSONA_PASS_TTL_SECONDS);
    store
        .revoke_pass(&pass.pass_id, None, NOW)
        .expect("taken back");
    assert!(store.member_exists("sir-test"));
    assert!(
        store
            .begin_activation("sir-test", &pass.secret, NOW)
            .is_err()
    );
}

#[test]
fn a_live_account_can_never_be_opened_by_a_new_pass() {
    let (_dir, store) = store_with_member();
    assert!(store.issue_pass("ann", None, "", NOW).is_err());
    let pass = invite(&store, "bo");
    let ticket = store
        .begin_activation("bo", &pass.secret, NOW)
        .expect("ticket");
    store
        .complete_activation(&ticket, WORD, "bo@example.com", KEY, None, NOW)
        .expect("in");
    assert!(store.issue_pass("bo", Some("ann"), "", NOW).is_err());
    assert!(
        store
            .reissue_pass(&pass.pass_id, Some("ann"), "", NOW)
            .is_err()
    );
    assert!(store.revoke_pass(&pass.pass_id, Some("ann"), NOW).is_err());
}

#[test]
fn the_short_code_forgives_typing_and_spends_the_file_with_it() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    let short = store
        .add_short_code(&pass.pass_id, Some("ann"), NOW)
        .expect("short");
    assert_eq!(short.len(), 9);
    let typed = format!(" {} ", short.to_lowercase().replace('-', " "));
    store.begin_activation("bo", &typed, NOW).expect("opens");
    assert!(store.begin_activation("bo", &pass.secret, NOW).is_err());
}

#[test]
fn the_short_code_lives_a_day_and_the_file_outlives_it() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    let short = store
        .add_short_code(&pass.pass_id, Some("ann"), NOW)
        .expect("short");
    let later = NOW + SHORT_CODE_TTL_SECONDS;
    assert!(store.begin_activation("bo", &short, later).is_err());
    store
        .begin_activation("bo", &pass.secret, later + 60)
        .expect("file still opens");
}

#[test]
fn five_wrong_tries_kill_the_short_code_only() {
    let (_dir, store) = store_with_member();
    let pass = invite(&store, "bo");
    let short = store
        .add_short_code(&pass.pass_id, Some("ann"), NOW)
        .expect("short");
    let wrong = if short.starts_with('A') {
        "BBBB-BBBB"
    } else {
        "AAAA-AAAA"
    };
    for _ in 0..SHORT_CODE_MAX_TRIES {
        assert!(store.begin_activation("bo", wrong, NOW).is_err());
    }
    // Past the throttle's delay, the short code is gone and the file is not.
    let later = NOW + 10;
    assert!(matches!(
        store.begin_activation("bo", &short, later),
        Err(AccountsError::Rejected)
    ));
    store
        .begin_activation("bo", &pass.secret, later + 10)
        .expect("file opens");
}
