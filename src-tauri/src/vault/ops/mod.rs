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
use std::time::{Instant, SystemTime, UNIX_EPOCH};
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

/// Unix seconds at `now`. `now` is close to this moment in the app; tests move it forward.
fn wall_seconds(now: Instant) -> i64 {
    let (real, wall) = (Instant::now(), SystemTime::now());
    let at = if now >= real {
        wall.checked_add(now - real)
    } else {
        wall.checked_sub(real - now)
    }
    .unwrap_or(wall);
    at.duration_since(UNIX_EPOCH).map_or(0, |elapsed| {
        i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
    })
}

/// Seconds left on the brake kept on disk (it survives closing Spark), 0 when there is none.
fn stored_wait(conn: &Connection, now: Instant) -> u64 {
    match repo::brake(conn) {
        Ok((_, until)) => u64::try_from(until.saturating_sub(wall_seconds(now))).unwrap_or(0),
        Err(error) => {
            error_log::report(
                Level::Warning,
                "vault",
                "the stored brake on wrong master passwords could not be read; only this session's applies",
                &error,
            );
            0
        }
    }
}

/// Refuses an attempt while either brake is on: this session's or the one kept on disk.
fn brake(conn: &Connection, service: &VaultService, now: Instant) -> Result<(), String> {
    let wait = service
        .check_attempt(now)
        .err()
        .unwrap_or(0)
        .max(stored_wait(conn, now));
    if wait > 0 {
        Err(format!("vault.throttled:{wait}"))
    } else {
        Ok(())
    }
}

/// Counts a wrong master password, in this session (when there is one) and on disk.
fn wrong_guess(conn: &Connection, service: Option<&VaultService>, now: Instant) {
    if let Some(service) = service {
        service.failure(now);
    }
    let stored = repo::brake(conn).and_then(|(failures, _)| {
        let failures = failures.saturating_add(1);
        let until = crate::brake::delay_after(failures).map_or(0, |delay| {
            wall_seconds(now).saturating_add(i64::try_from(delay).unwrap_or(0))
        });
        repo::set_brake(conn, failures, until)
    });
    if let Err(error) = stored {
        error_log::report(
            Level::Warning,
            "vault",
            "a wrong master password could not be counted on disk; only this session's brake applies",
            &error,
        );
    }
}

/// The right master password (or another way in) clears the brake kept on disk.
fn right_guess(conn: &Connection) {
    let cleared = repo::brake(conn).and_then(|(failures, until)| {
        if failures == 0 && until == 0 {
            Ok(())
        } else {
            repo::set_brake(conn, 0, 0)
        }
    });
    if let Err(error) = cleared {
        error_log::report(
            Level::Warning,
            "vault",
            "the brake on wrong master passwords could not be cleared on disk",
            &error,
        );
    }
}

/// Signs a header written before signing existed, now that the vault is open, so a copy with a newer
/// key that reaches this computer through sync can be checked against it. Best effort: the vault is
/// open either way.
fn sign_if_needed(conn: &Connection, header: &Header, key: &Key) {
    let outcome = crypto::ensure_signed(header, key)
        .map_err(|error| error.code().to_string())
        .and_then(|signed| match signed {
            Some(signed) => repo::update_header(conn, &signed),
            None => Ok(()),
        });
    if let Err(error) = outcome {
        error_log::report(
            Level::Warning,
            "vault",
            "the vault header could not be signed after unlocking; a newer key from sync will be refused until it is",
            &error,
        );
    }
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
        retry_after_seconds: if initialized {
            service.retry_after_seconds(now).max(stored_wait(conn, now))
        } else {
            0
        },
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
    brake(conn, service, now)?;
    let header = header(conn)?;
    match open(&header) {
        Ok(key) => {
            service.set_auto_lock_minutes(
                repo::auto_lock_minutes(conn)?.unwrap_or(DEFAULT_AUTO_LOCK_MINUTES),
            );
            sign_if_needed(conn, &header, &key);
            right_guess(conn);
            service.unlock(key, now);
            Ok(())
        }
        Err(error) => {
            if error == CryptoError::WrongSecret {
                wrong_guess(conn, Some(service), now);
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

/// Whether the vault may be erased now (it may not while the app lock opens only with its password).
/// Checked before the safety copy that precedes an erase, so a refused erase writes no copy.
pub fn check_reset(conn: &Connection) -> Result<(), String> {
    refuse_if_app_lock_needs_the_password(conn)
}

/// Starts over after both secrets were lost: every entry is deleted (they cannot be read anyway).
/// The command keeps a local backup with the encrypted vault first, so an erase can be undone.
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
