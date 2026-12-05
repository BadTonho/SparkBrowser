//! Vault operations on a database connection. The Tauri commands are thin wrappers around these, so
//! the rules (locking, the brake on wrong guesses, validation, what is logged) are tested without an app.
//!
//! Nothing here logs a password, a recovery key, an entry or a derived key; logs say what failed and where.
mod entries;
mod hello;
mod master_password;
#[cfg(test)]
mod tests;
mod transfer;

pub use entries::*;
pub use hello::*;
pub use master_password::*;
pub use transfer::*;

use super::crypto::{self, CryptoError, Header, Key};
use super::model::{Status, AUTO_LOCK_CHOICES, DEFAULT_AUTO_LOCK_MINUTES};
use super::service::VaultService;
use crate::database::vault_repo as repo;
use crate::error_log::{self, Level};
use rusqlite::Connection;
use std::time::Instant;
use zeroize::Zeroizing;

fn fail(error: CryptoError, place: &str) -> String {
    let level = match error {
        CryptoError::Corrupt | CryptoError::Unavailable => Level::Error,
        _ => Level::Warning,
    };
    error_log::report(
        level,
        "vault",
        &format!("{place} failed: {}", error.code()),
        "",
    );
    error.code().into()
}

fn header(conn: &Connection) -> Result<Header, String> {
    repo::load_header(conn)?.ok_or_else(|| "vault.not_initialized".to_string())
}

fn brake(service: &VaultService, now: Instant) -> Result<(), String> {
    service
        .check_attempt(now)
        .map_err(|seconds| format!("vault.throttled:{seconds}"))
}

pub fn status(conn: &Connection, service: &VaultService, now: Instant) -> Result<Status, String> {
    let header = repo::load_header(conn)?;
    let initialized = header.is_some();
    Ok(Status {
        initialized,
        has_password: header.as_ref().is_some_and(|h| h.password.is_some()),
        has_hello: header.as_ref().is_some_and(|h| h.hello.is_some()),
        // Whether this computer offers Windows Hello is the caller's to say (it needs the operating system).
        hello_available: false,
        require_hello: initialized && repo::require_hello(conn)?,
        unlocked: initialized && service.is_unlocked(now),
        entry_count: if initialized { repo::count(conn)? } else { 0 },
        auto_lock_minutes: repo::auto_lock_minutes(conn)?.unwrap_or(DEFAULT_AUTO_LOCK_MINUTES),
        retry_after_seconds: service.retry_after_seconds(now),
        weak_password: initialized
            && header.as_ref().is_some_and(|h| h.password.is_some())
            && service.weak_password(),
    })
}

/// Creates the vault and leaves it unlocked. Returns the recovery key, which is never stored.
/// It opens with the master password, with Windows Hello (`hello_secret`) or with both.
pub fn create(
    conn: &Connection,
    service: &VaultService,
    master_password: Option<&str>,
    hello_secret: Option<&[u8]>,
    now: Instant,
) -> Result<Zeroizing<String>, String> {
    if repo::load_header(conn)?.is_some() {
        return Err("vault.already_initialized".into());
    }
    let (header, key, recovery) =
        crypto::create(master_password, hello_secret).map_err(|e| fail(e, "creating the vault"))?;
    repo::create(conn, &header, DEFAULT_AUTO_LOCK_MINUTES)?;
    service.set_auto_lock_minutes(DEFAULT_AUTO_LOCK_MINUTES);
    service.unlock(key, now);
    service.note_password(master_password);
    error_log::report(Level::Info, "vault", "the password vault was created", "");
    Ok(Zeroizing::new(recovery))
}

fn unlock_with(
    conn: &Connection,
    service: &VaultService,
    now: Instant,
    how: &str,
    open: impl FnOnce(&Header) -> Result<Key, CryptoError>,
) -> Result<(), String> {
    brake(service, now)?;
    let header = header(conn)?;
    match open(&header) {
        Ok(key) => {
            service.set_auto_lock_minutes(
                repo::auto_lock_minutes(conn)?.unwrap_or(DEFAULT_AUTO_LOCK_MINUTES),
            );
            service.unlock(key, now);
            Ok(())
        }
        Err(error) => {
            if error == CryptoError::WrongSecret {
                service.failure(now);
            }
            Err(fail(error, &format!("unlocking the vault with {how}")))
        }
    }
}

pub fn unlock(
    conn: &Connection,
    service: &VaultService,
    password: &str,
    now: Instant,
) -> Result<(), String> {
    unlock_with(conn, service, now, "the password", |h| {
        crypto::unlock_with_password(h, password)
    })?;
    service.note_password(Some(password));
    Ok(())
}

pub fn unlock_with_recovery(
    conn: &Connection,
    service: &VaultService,
    recovery_key: &str,
    now: Instant,
) -> Result<(), String> {
    unlock_with(conn, service, now, "the recovery key", |h| {
        crypto::unlock_with_recovery(h, recovery_key)
    })
}

fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|_| fail(CryptoError::Unavailable, "creating an entry id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Turning the master password off, or erasing the vault, is refused while it is the only way to open
/// the app lock: the person would be locked out of their own browser.
fn refuse_if_app_lock_needs_the_password(conn: &Connection) -> Result<(), String> {
    if crate::app_lock::ops::depends_only_on_vault(conn)? {
        error_log::report(
            Level::Info,
            "vault",
            "a vault change was refused: the app lock opens only with the vault master password",
            "",
        );
        return Err("vault.required_by_app_lock".into());
    }
    Ok(())
}

pub fn set_auto_lock(
    conn: &Connection,
    service: &VaultService,
    minutes: u32,
    now: Instant,
) -> Result<(), String> {
    service.key(now)?;
    if !AUTO_LOCK_CHOICES.contains(&minutes) {
        return Err("vault.invalid_setting".into());
    }
    repo::set_auto_lock_minutes(conn, minutes)?;
    service.set_auto_lock_minutes(minutes);
    Ok(())
}

/// Starts over after both secrets were lost: every entry is deleted (they cannot be read anyway).
pub fn reset(conn: &Connection, service: &VaultService) -> Result<(), String> {
    refuse_if_app_lock_needs_the_password(conn)?;
    repo::wipe(conn)?;
    service.lock();
    error_log::report(
        Level::Warning,
        "vault",
        "the password vault was erased and reset",
        "",
    );
    Ok(())
}
