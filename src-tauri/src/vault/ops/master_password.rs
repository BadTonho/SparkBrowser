//! The master password: checking it, changing it, turning it on or off, and replacing the vault key.
use super::{
    brake, confirm_hello, fail, header, refuse_if_app_lock_needs_the_password, right_guess,
    stored_wait, wrong_guess,
};
use crate::database::vault_repo as repo;
use crate::error_log::{self, Level};
use crate::vault::crypto::{self, CryptoError, Header};
use crate::vault::service::VaultService;
use rusqlite::Connection;
use std::time::Instant;
use zeroize::Zeroizing;

/// Whether the vault of this profile opens with a master password (as opposed to Windows Hello only).
pub fn has_master_password(conn: &Connection) -> Result<bool, String> {
    Ok(repo::load_header(conn)?.is_some_and(|header| header.password.is_some()))
}

/// Whether `password` is the master password of the vault, **without opening it**: nothing is unlocked.
/// The app lock uses it to accept that password as one of the ways to open Spark, and applies its own
/// brake too. Guesses here also count toward the vault's brake kept on disk, so the two screens
/// together never allow more attempts than one of them; while that brake is on, the answer is
/// `lock.throttled:<seconds>`.
pub fn matches_master_password(conn: &Connection, password: &str) -> Result<bool, String> {
    let now = Instant::now();
    let wait = stored_wait(conn, now);
    if wait > 0 {
        return Err(format!("lock.throttled:{wait}"));
    }
    let header = header(conn)?;
    match crypto::unlock_with_password(&header, password) {
        Ok(_) => {
            right_guess(conn);
            Ok(true)
        }
        Err(CryptoError::WrongSecret) => {
            wrong_guess(conn, None, now);
            Ok(false)
        }
        Err(error) => Err(fail(error, "checking the vault password for the app lock")),
    }
}

/// Checks the master password of an open vault (it counts toward the brake on wrong guesses).
pub fn verify_password(
    conn: &Connection,
    service: &VaultService,
    current: &str,
    now: Instant,
) -> Result<Header, String> {
    service.key(now)?;
    brake(conn, service, now)?;
    let header = header(conn)?;
    if let Err(error) = crypto::unlock_with_password(&header, current) {
        if error == CryptoError::WrongSecret {
            wrong_guess(conn, Some(service), now);
        }
        return Err(fail(error, "confirming the current vault password"));
    }
    Ok(header)
}

/// Changes the master password. The current one is asked again even though the vault is open, and
/// counts toward the brake on wrong guesses. Entries and the recovery key are unaffected.
pub fn change_password(
    conn: &Connection,
    service: &VaultService,
    current: &str,
    new_password: &str,
    now: Instant,
) -> Result<(), String> {
    service.key(now)?;
    brake(conn, service, now)?;
    let header = header(conn)?;
    let key = match crypto::unlock_with_password(&header, current) {
        Ok(key) => key,
        Err(error) => {
            if error == CryptoError::WrongSecret {
                wrong_guess(conn, Some(service), now);
            }
            return Err(fail(error, "confirming the current vault password"));
        }
    };
    let updated = crypto::change_password(&header, &key, new_password)
        .map_err(|e| fail(e, "changing the vault password"))?;
    repo::update_header(conn, &updated)?;
    service.note_password(Some(new_password));
    error_log::report(
        Level::Info,
        "vault",
        "the vault master password was changed",
        "",
    );
    Ok(())
}

/// Replaces the vault key after a password that may have leaked: a new data key, every entry and card
/// or contact encrypted again with it, a new master password (`new_password`), a new recovery key
/// (returned, shown once) and Windows Hello wrapped again (`hello_secret`, when the vault uses it).
/// Copies of the vault made before (a backup, the file itself) keep the old key, so the old password
/// and recovery key open nothing written from now on. The person proves who they are with the current
/// master password, or with Windows Hello for a vault without one. Everything is written in one
/// transaction: a failure leaves the vault as it was.
pub fn rotate_key(
    conn: &Connection,
    service: &VaultService,
    current: Option<&str>,
    new_password: Option<&str>,
    hello_secret: Option<&[u8]>,
    now: Instant,
) -> Result<Zeroizing<String>, String> {
    let old_key = service.key(now)?;
    brake(conn, service, now)?;
    let header = header(conn)?;
    let proof = match (&header.password, current, hello_secret) {
        (Some(_), Some(password), _) => crypto::unlock_with_password(&header, password),
        (None, _, Some(secret)) => crypto::unlock_with_hello(&header, secret),
        _ => Err(CryptoError::WrongSecret),
    };
    if let Err(error) = proof {
        if error == CryptoError::WrongSecret && header.password.is_some() {
            wrong_guess(conn, Some(service), now);
        }
        return Err(fail(error, "confirming who replaces the vault key"));
    }
    let (rotated, new_key, recovery) =
        crypto::rotate(&header, &old_key, new_password, hello_secret)
            .map_err(|e| fail(e, "replacing the vault key"))?;
    let recovery = Zeroizing::new(recovery);
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut unreadable = 0usize;
    for row in repo::rows(&tx)? {
        match crypto::open_entry(&old_key, &row.id, &row.blob) {
            Ok(plain) => {
                let blob = crypto::seal_entry(&new_key, &row.id, &plain)
                    .map_err(|e| fail(e, "encrypting a vault entry with the new key"))?;
                repo::put(&tx, &row.id, &blob, row.updated_at)?;
            }
            // Already unreadable with the old key: it stays as it is, as unreadable as before.
            Err(_) => unreadable += 1,
        }
    }
    for kind in [
        crate::vault::records::KIND_CARD,
        crate::vault::records::KIND_CONTACT,
    ] {
        for row in repo::records(&tx, kind)? {
            match crypto::open_entry(&old_key, &row.id, &row.blob) {
                Ok(plain) => {
                    let blob = crypto::seal_entry(&new_key, &row.id, &plain)
                        .map_err(|e| fail(e, "encrypting a card or contact with the new key"))?;
                    repo::put_record(&tx, &row.id, &row.kind, &blob, row.updated_at)?;
                }
                Err(_) => unreadable += 1,
            }
        }
    }
    repo::update_header(&tx, &rotated)?;
    tx.commit().map_err(|e| e.to_string())?;
    service.unlock(new_key, now);
    service.note_password(new_password);
    if unreadable > 0 {
        error_log::report(
            Level::Warning,
            "vault",
            "vault items that could not be decrypted were left as they were while the vault key was replaced",
            &format!("{unreadable} items"),
        );
    }
    error_log::report(
        Level::Info,
        "vault",
        "the vault key was replaced (rotation)",
        &format!("generation {}", rotated.generation),
    );
    Ok(recovery)
}

/// Turns the master password on, for a vault that only opened with Windows Hello. Windows Hello is
/// asked again (`hello_secret`): an open vault alone must not let someone add a password they know,
/// which would open the vault after it locks and could be guessed offline in a backup.
pub fn enable_password(
    conn: &Connection,
    service: &VaultService,
    new_password: &str,
    hello_secret: &[u8],
    now: Instant,
) -> Result<(), String> {
    let key = service.key(now)?;
    let header = header(conn)?;
    if header.password.is_some() {
        return Err("vault.method_already_on".into());
    }
    crypto::validate_master_password(new_password)
        .map_err(|e| fail(e, "turning on the vault master password"))?;
    confirm_hello(conn, hello_secret)?;
    let updated = crypto::change_password(&header, &key, new_password)
        .map_err(|e| fail(e, "turning on the vault master password"))?;
    repo::update_header(conn, &updated)?;
    service.note_password(Some(new_password));
    error_log::report(
        Level::Info,
        "vault",
        "the vault master password was turned on",
        "",
    );
    Ok(())
}

/// Turns the master password off. The current one is asked again, and Windows Hello must remain.
pub fn disable_password(
    conn: &Connection,
    service: &VaultService,
    current: &str,
    now: Instant,
) -> Result<(), String> {
    let header = verify_password(conn, service, current, now)?;
    let key = service.key(now)?;
    // The app lock may rely on this very password: removing it would make Spark impossible to open.
    refuse_if_app_lock_needs_the_password(conn)?;
    let updated = crypto::remove_password(&header, &key)
        .map_err(|e| fail(e, "turning off the vault master password"))?;
    repo::update_header(conn, &updated)?;
    error_log::report(
        Level::Info,
        "vault",
        "the vault master password was turned off",
        "",
    );
    Ok(())
}
