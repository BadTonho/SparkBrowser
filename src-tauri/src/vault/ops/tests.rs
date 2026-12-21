use super::*;
use crate::vault::model::EntryData;
use std::time::Duration;
const PASSWORD: &str = "correct horse battery";

fn setup() -> (Connection, VaultService, Instant) {
    let conn = Connection::open_in_memory().unwrap();
    repo::migrate(&conn).unwrap();
    crate::database::app_lock_repo::migrate(&conn).unwrap();
    (conn, VaultService::default(), Instant::now())
}

#[test]
fn the_two_factor_secret_is_encrypted_with_the_entry_and_survives_a_reveal() {
    let (conn, service, now) = setup();
    service.unlock(crypto::create(Some(PASSWORD), None).unwrap().1, now);
    let mut with_2fa = entry("Mail", "pw");
    with_2fa.totp = "GEZDGNBVGY3TQOJQ".into();
    let summary = save(&conn, &service, None, &with_2fa, 1, now).unwrap();
    assert!(summary.has_totp);
    let row = repo::row(&conn, &summary.id).unwrap().unwrap();
    assert!(!String::from_utf8_lossy(&row.blob).contains("GEZDG"));
    assert_eq!(
        reveal(&conn, &service, &summary.id, now).unwrap().data.totp,
        "GEZDGNBVGY3TQOJQ"
    );
    // A login without 2FA stays without it.
    let plain = save(&conn, &service, None, &entry("Shop", "pw"), 1, now).unwrap();
    assert!(!plain.has_totp);
    // A wrong secret is refused before anything is stored.
    let mut bad = entry("Bad", "pw");
    bad.totp = "!!".into();
    assert_eq!(
        save(&conn, &service, None, &bad, 1, now).unwrap_err(),
        "vault.invalid_totp"
    );
}

fn entry(title: &str, password: &str) -> EntryData {
    EntryData {
        title: title.into(),
        url: "https://example.test".into(),
        username: "me@example.test".into(),
        password: password.into(),
        notes: "private note".into(),
        totp: String::new(),
    }
}

#[test]
fn a_new_master_password_needs_twelve_characters_and_a_weak_one_is_reported() {
    let (conn, service, now) = setup();
    assert_eq!(
        create(&conn, &service, Some("elevenchars"), None, now).unwrap_err(),
        "vault.password_invalid"
    );
    create(&conn, &service, Some("aaaaaaaaaaaa"), None, now).unwrap();
    assert!(
        status(&conn, &service, now).unwrap().weak_password,
        "long enough but easy to guess"
    );
    assert_eq!(
        change_password(&conn, &service, "aaaaaaaaaaaa", "elevenchars", now).unwrap_err(),
        "vault.password_invalid"
    );
    change_password(&conn, &service, "aaaaaaaaaaaa", PASSWORD, now).unwrap();
    assert!(!status(&conn, &service, now).unwrap().weak_password);
    service.lock();
    let fresh = VaultService::default();
    unlock(&conn, &fresh, PASSWORD, now).unwrap();
    assert!(!status(&conn, &fresh, now).unwrap().weak_password);
}

#[test]
fn replacing_the_key_encrypts_everything_again_and_the_old_secrets_stop_working() {
    let (conn, service, now) = setup();
    let old_recovery = create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let saved = save(&conn, &service, None, &entry("Mail", "pw-1"), 1, now).unwrap();
    let card = super::super::records::save(
        &conn,
        &service,
        None,
        super::super::records::Record::Card(super::super::records::Card {
            nickname: String::new(),
            holder: "Ana".into(),
            number: "4242424242424242".into(),
            exp_month: 7,
            exp_year: 2031,
        }),
        1,
        now,
    )
    .unwrap();
    let before = header(&conn).unwrap();
    let old_blob = repo::row(&conn, &saved.id).unwrap().unwrap().blob;
    assert_eq!(
        rotate_key(
            &conn,
            &service,
            Some("wrong password!"),
            Some("a brand new password"),
            None,
            now
        )
        .unwrap_err(),
        "vault.wrong_secret"
    );
    assert_eq!(
        rotate_key(&conn, &service, Some(PASSWORD), Some("short"), None, now).unwrap_err(),
        "vault.password_invalid"
    );
    assert_eq!(
        header(&conn).unwrap(),
        before,
        "a refused rotation changes nothing"
    );
    let recovery = rotate_key(
        &conn,
        &service,
        Some(PASSWORD),
        Some("a brand new password"),
        None,
        now,
    )
    .unwrap();
    assert_ne!(*recovery, *old_recovery);
    let after = header(&conn).unwrap();
    assert_eq!(after.generation, 1);
    assert_eq!(
        crypto::identity(&after),
        crypto::identity(&before),
        "the same vault"
    );
    assert_ne!(repo::row(&conn, &saved.id).unwrap().unwrap().blob, old_blob);
    // Everything still reads with the new key, and only the new secrets open the vault.
    assert_eq!(
        reveal(&conn, &service, &saved.id, now)
            .unwrap()
            .data
            .password,
        "pw-1"
    );
    assert!(super::super::records::reveal(&conn, &service, &card.id, now).is_ok());
    assert!(crypto::unlock_with_password(&after, PASSWORD).is_err());
    assert!(crypto::unlock_with_recovery(&after, &old_recovery).is_err());
    let fresh = VaultService::default();
    unlock(&conn, &fresh, "a brand new password", now).unwrap();
    assert_eq!(
        reveal(&conn, &fresh, &saved.id, now).unwrap().data.password,
        "pw-1"
    );
    unlock_with_recovery(&conn, &VaultService::default(), &recovery, now).unwrap();
}

#[test]
fn creating_unlocks_gives_a_recovery_key_and_cannot_be_repeated() {
    let (conn, service, now) = setup();
    assert!(!status(&conn, &service, now).unwrap().initialized);
    let recovery = create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    assert_eq!(recovery.len(), 39);
    let s = status(&conn, &service, now).unwrap();
    assert!(s.initialized && s.unlocked && s.entry_count == 0);
    assert_eq!(
        create(&conn, &service, Some(PASSWORD), None, now).unwrap_err(),
        "vault.already_initialized"
    );
    let (other, other_service, _) = setup();
    assert_eq!(
        create(&other, &other_service, Some("short"), None, now).unwrap_err(),
        "vault.password_invalid"
    );
    assert!(!status(&other, &other_service, now).unwrap().initialized);
}

#[test]
fn entries_are_encrypted_at_rest_listed_without_secrets_and_revealed_on_request() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let saved = save(
        &conn,
        &service,
        None,
        &entry("Bank", "hunter2-secret"),
        10,
        now,
    )
    .unwrap();
    save(&conn, &service, None, &entry("alpha", "p"), 11, now).unwrap();
    // Nothing readable in the database.
    for row in repo::rows(&conn).unwrap() {
        let text = String::from_utf8_lossy(&row.blob).to_string();
        assert!(
            !text.contains("hunter2") && !text.contains("Bank") && !text.contains("example.test")
        );
    }
    let listing = list(&conn, &service, now).unwrap();
    assert_eq!(
        listing
            .entries
            .iter()
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>(),
        ["alpha", "Bank"]
    );
    assert!(!serde_json::to_string(&listing).unwrap().contains("hunter2"));
    let shown = reveal(&conn, &service, &saved.id, now).unwrap();
    assert_eq!(shown.data.password, "hunter2-secret");
    assert_eq!(shown.data.notes, "private note");
}

#[test]
fn saving_can_replace_an_entry_and_deleting_removes_it() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let first = save(&conn, &service, None, &entry("Site", "one"), 1, now).unwrap();
    save(
        &conn,
        &service,
        Some(&first.id),
        &entry("Site", "two"),
        2,
        now,
    )
    .unwrap();
    assert_eq!(list(&conn, &service, now).unwrap().entries.len(), 1);
    assert_eq!(
        reveal(&conn, &service, &first.id, now)
            .unwrap()
            .data
            .password,
        "two"
    );
    assert_eq!(
        save(
            &conn,
            &service,
            Some(&"0".repeat(32)),
            &entry("x", "y"),
            3,
            now
        )
        .unwrap_err(),
        "vault.not_found"
    );
    assert_eq!(
        save(&conn, &service, None, &entry("  ", "y"), 3, now).unwrap_err(),
        "vault.invalid_entry"
    );
    delete(&conn, &service, &first.id, now).unwrap();
    assert_eq!(
        delete(&conn, &service, &first.id, now).unwrap_err(),
        "vault.not_found"
    );
    assert_eq!(
        reveal(&conn, &service, "nonsense", now).unwrap_err(),
        "vault.not_found"
    );
}

#[test]
fn nothing_works_while_locked_and_unlocking_needs_the_right_secret() {
    let (conn, service, now) = setup();
    let recovery = create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let saved = save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    service.lock();
    for result in [
        list(&conn, &service, now).map(|_| ()),
        reveal(&conn, &service, &saved.id, now).map(|_| ()),
        save(&conn, &service, None, &entry("x", "y"), 1, now).map(|_| ()),
        delete(&conn, &service, &saved.id, now),
        set_auto_lock(&conn, &service, 15, now),
        change_password(&conn, &service, PASSWORD, "another password", now),
    ] {
        assert_eq!(result.unwrap_err(), "vault.locked");
    }
    assert_eq!(
        unlock(&conn, &service, "wrong password", now).unwrap_err(),
        "vault.wrong_secret"
    );
    assert!(!status(&conn, &service, now).unwrap().unlocked);
    unlock(&conn, &service, PASSWORD, now).unwrap();
    assert_eq!(list(&conn, &service, now).unwrap().entries.len(), 1);
    service.lock();
    unlock_with_recovery(&conn, &service, &recovery, now).unwrap();
    assert!(status(&conn, &service, now).unwrap().unlocked);
}

#[test]
fn repeated_wrong_guesses_are_slowed_down_even_for_the_right_password() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    service.lock();
    for _ in 0..3 {
        assert_eq!(
            unlock(&conn, &service, "nope nope nope", now).unwrap_err(),
            "vault.wrong_secret"
        );
    }
    let blocked = unlock(&conn, &service, PASSWORD, now).unwrap_err();
    assert!(blocked.starts_with("vault.throttled:"), "{blocked}");
    assert!(status(&conn, &service, now).unwrap().retry_after_seconds > 0);
    unlock(&conn, &service, PASSWORD, now + Duration::from_secs(5)).unwrap();
}

#[test]
fn changing_the_master_password_needs_the_current_one_and_keeps_the_entries() {
    let (conn, service, now) = setup();
    let recovery = create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let saved = save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    assert_eq!(
        change_password(
            &conn,
            &service,
            "not it at all",
            "a brand new password",
            now
        )
        .unwrap_err(),
        "vault.wrong_secret"
    );
    assert_eq!(
        change_password(&conn, &service, PASSWORD, "short", now).unwrap_err(),
        "vault.password_invalid"
    );
    change_password(&conn, &service, PASSWORD, "a brand new password", now).unwrap();
    service.lock();
    assert!(unlock(&conn, &service, PASSWORD, now).is_err());
    unlock(
        &conn,
        &service,
        "a brand new password",
        now + Duration::from_secs(120),
    )
    .unwrap();
    assert_eq!(
        reveal(&conn, &service, &saved.id, now + Duration::from_secs(120))
            .unwrap()
            .data
            .password,
        "pw"
    );
    service.lock();
    unlock_with_recovery(&conn, &service, &recovery, now + Duration::from_secs(120)).unwrap();
}

const HELLO: &[u8] = b"a signature produced by windows hello after the user proved who they are";

#[test]
fn a_vault_can_be_created_and_opened_with_windows_hello_alone() {
    let (conn, service, now) = setup();
    let recovery = create(&conn, &service, None, Some(HELLO), now).unwrap();
    let saved = save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    let s = status(&conn, &service, now).unwrap();
    assert!(s.has_hello && !s.has_password);
    service.lock();
    assert_eq!(
        unlock(&conn, &service, PASSWORD, now).unwrap_err(),
        "vault.method_unavailable"
    );
    unlock_with_hello(&conn, &service, HELLO, now).unwrap();
    assert_eq!(
        reveal(&conn, &service, &saved.id, now)
            .unwrap()
            .data
            .password,
        "pw"
    );
    service.lock();
    unlock_with_recovery(&conn, &service, &recovery, now).unwrap();
    assert_eq!(
        create(&conn, &service, None, None, now).unwrap_err(),
        "vault.already_initialized"
    );
    let (other, other_service, _) = setup();
    assert_eq!(
        create(&other, &other_service, None, None, now).unwrap_err(),
        "vault.last_method"
    );
}

#[test]
fn a_failed_windows_hello_unlock_is_not_a_wrong_guess() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), Some(HELLO), now).unwrap();
    service.lock();
    for _ in 0..5 {
        assert_eq!(
            unlock_with_hello(
                &conn,
                &service,
                b"another signature that is long enough",
                now
            )
            .unwrap_err(),
            "vault.hello_failed"
        );
    }
    assert!(
        service.check_attempt(now).is_ok(),
        "no brake for Windows Hello failures"
    );
    unlock(&conn, &service, PASSWORD, now).unwrap();
}

#[test]
fn the_methods_are_turned_on_and_off_independently_but_one_always_remains() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let saved = save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    assert_eq!(
        disable_password(&conn, &service, PASSWORD, now).unwrap_err(),
        "vault.last_method"
    );
    disable_hello(&conn, &service, None, now).unwrap(); // already off: nothing to do, nothing lost
    enable_hello(&conn, &service, HELLO, now).unwrap();
    assert!(status(&conn, &service, now).unwrap().has_hello);
    assert_eq!(
        disable_password(&conn, &service, "not it at all", now).unwrap_err(),
        "vault.wrong_secret"
    );
    disable_password(&conn, &service, PASSWORD, now).unwrap();
    service.lock();
    assert!(unlock(&conn, &service, PASSWORD, now + Duration::from_secs(120)).is_err());
    unlock_with_hello(&conn, &service, HELLO, now).unwrap();
    assert_eq!(
        reveal(&conn, &service, &saved.id, now)
            .unwrap()
            .data
            .password,
        "pw"
    );
    assert_eq!(
        enable_password(&conn, &service, "short", HELLO, now).unwrap_err(),
        "vault.password_invalid"
    );
    // An open vault is not enough: Windows Hello must confirm who adds the password.
    assert_eq!(
        enable_password(
            &conn,
            &service,
            "a brand new password",
            b"another signature that is long enough",
            now
        )
        .unwrap_err(),
        "vault.hello_failed"
    );
    assert!(!has_master_password(&conn).unwrap());
    enable_password(&conn, &service, "a brand new password", HELLO, now).unwrap();
    assert_eq!(
        enable_password(&conn, &service, "another password", HELLO, now).unwrap_err(),
        "vault.method_already_on"
    );
    disable_hello(&conn, &service, None, now).unwrap();
    service.lock();
    assert!(unlock_with_hello(&conn, &service, HELLO, now).is_err());
    unlock(&conn, &service, "a brand new password", now).unwrap();
    enable_hello(&conn, &service, HELLO, now).unwrap();
    service.lock();
    for result in [
        enable_hello(&conn, &service, HELLO, now),
        disable_hello(&conn, &service, None, now),
        enable_password(&conn, &service, "a brand new password", HELLO, now),
        disable_password(&conn, &service, "a brand new password", now),
    ] {
        assert_eq!(result.unwrap_err(), "vault.locked");
    }
}

#[test]
fn showing_a_password_needs_the_master_password_or_windows_hello_every_time() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), Some(HELLO), now).unwrap();
    let saved = save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    // The vault is open, yet nothing is shown without a proof, and a wrong one is refused.
    let shown =
        reveal_confirmed(&conn, &service, &saved.id, Proof::Password(PASSWORD), now).unwrap();
    assert_eq!(shown.data.password, "pw");
    assert_eq!(
        reveal_confirmed(
            &conn,
            &service,
            &saved.id,
            Proof::Password("not it at all"),
            now
        )
        .unwrap_err(),
        "vault.wrong_secret"
    );
    assert_eq!(
        reveal_confirmed(
            &conn,
            &service,
            &saved.id,
            Proof::Hello(b"another signature that is long enough"),
            now
        )
        .unwrap_err(),
        "vault.hello_failed"
    );
    assert_eq!(
        reveal_confirmed(&conn, &service, &saved.id, Proof::Hello(HELLO), now)
            .unwrap()
            .data
            .password,
        "pw"
    );
    assert_eq!(
        reveal_confirmed(&conn, &service, "nonsense", Proof::Password(PASSWORD), now).unwrap_err(),
        "vault.not_found"
    );
    // Wrong master passwords slow down, like at the unlock screen.
    for _ in 0..3 {
        let _ = reveal_confirmed(
            &conn,
            &service,
            &saved.id,
            Proof::Password("nope nope nope"),
            now,
        );
    }
    assert!(
        reveal_confirmed(&conn, &service, &saved.id, Proof::Password(PASSWORD), now)
            .unwrap_err()
            .starts_with("vault.throttled:")
    );
    // When Windows Hello is required each time, a typed password no longer works.
    let later = now + Duration::from_secs(120);
    set_require_hello(&conn, &service, true, None, later).unwrap();
    assert_eq!(
        reveal_confirmed(&conn, &service, &saved.id, Proof::Password(PASSWORD), later).unwrap_err(),
        "vault.hello_required"
    );
    assert!(reveal_confirmed(&conn, &service, &saved.id, Proof::Hello(HELLO), later).is_ok());
    service.lock();
    assert_eq!(
        reveal_confirmed(&conn, &service, &saved.id, Proof::Hello(HELLO), later).unwrap_err(),
        "vault.locked"
    );
}

#[test]
fn asking_for_windows_hello_each_time_guards_passwords_and_needs_windows_hello() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    assert_eq!(
        set_require_hello(&conn, &service, true, None, now).unwrap_err(),
        "vault.method_unavailable"
    );
    enable_hello(&conn, &service, HELLO, now).unwrap();
    assert!(confirm_if_required(&conn, None).is_ok(), "off by default");
    set_require_hello(&conn, &service, true, None, now).unwrap();
    assert!(status(&conn, &service, now).unwrap().require_hello);
    assert_eq!(
        confirm_if_required(&conn, None).unwrap_err(),
        "vault.hello_required"
    );
    assert_eq!(
        confirm_if_required(&conn, Some(b"another signature that is long enough")).unwrap_err(),
        "vault.hello_failed"
    );
    confirm_if_required(&conn, Some(HELLO)).unwrap();
    // Changing it while it is on needs the proof too.
    assert_eq!(
        set_require_hello(&conn, &service, false, None, now).unwrap_err(),
        "vault.hello_required"
    );
    set_require_hello(&conn, &service, false, Some(HELLO), now).unwrap();
    set_require_hello(&conn, &service, true, None, now).unwrap();
    // Turning Windows Hello off while require_hello is on needs Windows Hello proof first,
    // and then drops the setting with it so passwords never get stuck.
    assert_eq!(
        disable_hello(&conn, &service, None, now).unwrap_err(),
        "vault.hello_required"
    );
    disable_hello(&conn, &service, Some(HELLO), now).unwrap();
    assert!(!status(&conn, &service, now).unwrap().require_hello);
    assert!(confirm_if_required(&conn, None).is_ok());
}

#[test]
fn an_import_adds_new_entries_once_and_an_export_lists_everything() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    save(&conn, &service, None, &entry("Existing", "pw"), 1, now).unwrap();
    let mut same = entry("Another title", "pw");
    same.url = "HTTPS://EXAMPLE.TEST".into();
    same.username = "ME@example.test".into();
    let fresh = EntryData {
        title: "Fresh".into(),
        url: "https://fresh.test".into(),
        username: "u".into(),
        password: "p".into(),
        notes: String::new(),
        totp: String::new(),
    };
    let mut invalid = fresh.clone();
    invalid.title = " ".into();
    let result = import_entries(
        &conn,
        &service,
        vec![same, fresh.clone(), fresh, invalid],
        5,
        now,
    )
    .unwrap();
    assert_eq!(
        result,
        ImportResult {
            imported: 1,
            duplicates: 2,
            skipped: 1
        }
    );
    assert_eq!(list(&conn, &service, now).unwrap().entries.len(), 2);
    let (all, unreadable) = export_entries(&conn, &service, now).unwrap();
    assert_eq!((all.len(), unreadable), (2, 0));
    assert_eq!(all[0].title, "Existing");
    service.lock();
    assert_eq!(
        import_entries(&conn, &service, vec![], 5, now).unwrap_err(),
        "vault.locked"
    );
    assert_eq!(
        export_entries(&conn, &service, now).unwrap_err(),
        "vault.locked"
    );
}

#[test]
fn verifying_the_password_counts_wrong_guesses() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    verify_password(&conn, &service, PASSWORD, now).unwrap();
    for _ in 0..3 {
        assert_eq!(
            verify_password(&conn, &service, "nope nope nope", now).unwrap_err(),
            "vault.wrong_secret"
        );
    }
    assert!(verify_password(&conn, &service, PASSWORD, now)
        .unwrap_err()
        .starts_with("vault.throttled:"));
}

#[test]
fn auto_lock_choices_are_validated_and_applied() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    assert_eq!(
        set_auto_lock(&conn, &service, 7, now).unwrap_err(),
        "vault.invalid_setting"
    );
    set_auto_lock(&conn, &service, 1, now).unwrap();
    assert_eq!(status(&conn, &service, now).unwrap().auto_lock_minutes, 1);
    assert!(!service.is_unlocked(now + Duration::from_secs(61)));
}

#[test]
fn a_damaged_entry_is_reported_but_does_not_hide_the_others() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let good = save(&conn, &service, None, &entry("Good", "pw"), 1, now).unwrap();
    let bad = save(&conn, &service, None, &entry("Bad", "pw"), 2, now).unwrap();
    let mut row = repo::row(&conn, &bad.id).unwrap().unwrap();
    *row.blob.last_mut().unwrap() ^= 1;
    repo::put(&conn, &row.id, &row.blob, 2).unwrap();
    let listing = list(&conn, &service, now).unwrap();
    assert_eq!(listing.entries.len(), 1);
    assert_eq!(listing.entries[0].id, good.id);
    assert_eq!(listing.unreadable, 1);
    assert_eq!(
        reveal(&conn, &service, &bad.id, now).unwrap_err(),
        "vault.corrupt"
    );
}

#[test]
fn resetting_erases_everything_and_allows_a_new_vault() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    save(&conn, &service, None, &entry("Site", "pw"), 1, now).unwrap();
    reset(&conn, &service).unwrap();
    let s = status(&conn, &service, now).unwrap();
    assert!(!s.initialized && !s.unlocked && s.entry_count == 0);
    create(&conn, &service, Some("a brand new password"), None, now).unwrap();
    assert_eq!(list(&conn, &service, now).unwrap().entries.len(), 0);
}

#[test]
fn the_master_password_and_the_vault_stay_while_the_app_lock_needs_them() {
    use crate::app_lock::ops::{enable, First};
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    enable(&conn, First::Vault(PASSWORD)).unwrap();
    assert_eq!(
        disable_password(&conn, &service, PASSWORD, now).unwrap_err(),
        "vault.required_by_app_lock"
    );
    assert_eq!(
        reset(&conn, &service).unwrap_err(),
        "vault.required_by_app_lock"
    );
    assert!(has_master_password(&conn).unwrap(), "nothing was removed");
    // Once another way in exists, the vault is free to change.
    crate::app_lock::ops::add_hello(
        &conn,
        &crate::app_lock::ops::Proof::Vault(PASSWORD),
        b"sig",
        0,
    )
    .unwrap();
    reset(&conn, &service).unwrap();
}

#[test]
fn the_brake_on_wrong_guesses_survives_closing_spark() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    service.lock();
    for _ in 0..3 {
        assert_eq!(
            unlock(&conn, &service, "nope nope nope", now).unwrap_err(),
            "vault.wrong_secret"
        );
    }
    // A new process starts with a new, empty brake in memory; the one on disk still applies.
    let restarted = VaultService::default();
    assert!(unlock(&conn, &restarted, PASSWORD, now)
        .unwrap_err()
        .starts_with("vault.throttled:"));
    assert!(status(&conn, &restarted, now).unwrap().retry_after_seconds > 0);
    let later = now + Duration::from_secs(5);
    unlock(&conn, &restarted, PASSWORD, later).unwrap();
    assert_eq!(
        repo::brake(&conn).unwrap(),
        (0, 0),
        "the right password clears it"
    );
}

#[test]
fn guesses_through_the_app_lock_count_toward_the_vault_brake() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    for _ in 0..3 {
        assert!(!matches_master_password(&conn, "nope nope nope").unwrap());
    }
    assert!(matches_master_password(&conn, PASSWORD)
        .unwrap_err()
        .starts_with("lock.throttled:"));
    service.lock();
    assert!(unlock(&conn, &service, PASSWORD, now)
        .unwrap_err()
        .starts_with("vault.throttled:"));
}

#[test]
fn a_password_is_copied_by_id_only_right_after_it_was_shown_with_a_proof() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let one = save(&conn, &service, None, &entry("One", "pw-1"), 1, now).unwrap();
    let two = save(&conn, &service, None, &entry("Two", "pw-2"), 1, now).unwrap();
    assert_eq!(
        copy_allowed(&service, &one.id, now).unwrap_err(),
        "vault.confirm_required"
    );
    reveal_confirmed(&conn, &service, &one.id, Proof::Password(PASSWORD), now).unwrap();
    copy_allowed(&service, &one.id, now).unwrap();
    assert_eq!(
        copy_allowed(&service, &two.id, now).unwrap_err(),
        "vault.confirm_required"
    );
    service.lock();
    assert_eq!(
        copy_allowed(&service, &one.id, now).unwrap_err(),
        "vault.locked"
    );
}

#[test]
fn opening_the_vault_signs_a_header_written_before_signing() {
    let (conn, service, now) = setup();
    create(&conn, &service, Some(PASSWORD), None, now).unwrap();
    let mut legacy = header(&conn).unwrap();
    legacy.signing_key = None;
    legacy.signature = None;
    repo::update_header(&conn, &legacy).unwrap();
    service.lock();
    unlock(&conn, &service, PASSWORD, now).unwrap();
    let signed = header(&conn).unwrap();
    assert!(signed.signing_key.is_some() && signed.signature.is_some());
    // Nothing else changed: the same password and recovery copies.
    assert_eq!(signed.password, legacy.password);
    assert_eq!(signed.recovery, legacy.recovery);
}
