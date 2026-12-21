//! Windows Hello as a way to open the vault, and as the proof asked for each password shown.
use super::{fail, header, right_guess, sign_if_needed};
use crate::database::vault_repo as repo;
use crate::error_log::{self, Level};
use crate::vault::crypto::{self, CryptoError};
use crate::vault::model::DEFAULT_AUTO_LOCK_MINUTES;
use crate::vault::service::VaultService;
use rusqlite::Connection;
use std::time::Instant;

/// Opens the vault with the secret Windows Hello produced. The operating system already made the person
/// prove who they are, so a failure here is not a wrong guess and does not count toward the brake.
pub fn unlock_with_hello(
    conn: &Connection,
    service: &VaultService,
    secret: &[u8],
    now: Instant,
) -> Result<(), String> {
    let header = header(conn)?;
    match crypto::unlock_with_hello(&header, secret) {
        Ok(key) => {
            service.set_auto_lock_minutes(
                repo::auto_lock_minutes(conn)?.unwrap_or(DEFAULT_AUTO_LOCK_MINUTES),
            );
            sign_if_needed(conn, &header, &key);
            right_guess(conn);
            service.unlock(key, now);
            Ok(())
        }
        Err(error) => Err(hello_failure(
            error,
            "unlocking the vault with Windows Hello",
        )),
    }
}

/// A Windows Hello secret that does not open the vault is not a wrong guess (Windows controls who can
/// produce it), so it is reported as its own failure and never feeds the brake.
fn hello_failure(error: CryptoError, place: &str) -> String {
    let error = if error == CryptoError::WrongSecret {
        CryptoError::Unavailable
    } else {
        error
    };
    error_log::report(
        Level::Warning,
        "vault",
        &format!("{place} failed: the Windows Hello key no longer opens it"),
        error.code(),
    );
    match error {
        CryptoError::Unavailable => "vault.hello_failed".to_string(),
        other => other.code().to_string(),
    }
}

/// True when Windows Hello must be confirmed again before a password is shown, copied or exported.
pub fn requires_hello(conn: &Connection) -> Result<bool, String> {
    repo::require_hello(conn)
}

/// Checks a Windows Hello secret against the vault without opening it.
pub fn confirm_hello(conn: &Connection, secret: &[u8]) -> Result<(), String> {
    crypto::unlock_with_hello(&header(conn)?, secret)
        .map(|_| ())
        .map_err(|e| hello_failure(e, "confirming Windows Hello"))
}

/// Refuses the action when the vault asks for Windows Hello each time and no valid proof came with it.
pub fn confirm_if_required(conn: &Connection, proof: Option<&[u8]>) -> Result<(), String> {
    if !repo::require_hello(conn)? {
        return Ok(());
    }
    match proof {
        Some(secret) => confirm_hello(conn, secret),
        None => Err("vault.hello_required".into()),
    }
}

/// Turns "ask for Windows Hello each time" on or off. It needs Windows Hello to be one of the ways to
/// unlock, and changing it while it is on needs a fresh Windows Hello confirmation.
pub fn set_require_hello(
    conn: &Connection,
    service: &VaultService,
    on: bool,
    proof: Option<&[u8]>,
    now: Instant,
) -> Result<(), String> {
    service.key(now)?;
    if on && header(conn)?.hello.is_none() {
        return Err("vault.method_unavailable".into());
    }
    confirm_if_required(conn, proof)?;
    repo::set_require_hello(conn, on)?;
    error_log::report(
        Level::Info,
        "vault",
        if on {
            "Windows Hello is now asked for every password shown or copied"
        } else {
            "Windows Hello is no longer asked for every password shown or copied"
        },
        "",
    );
    Ok(())
}

/// Whether the vault of this profile opens with Windows Hello.
pub fn has_hello(conn: &Connection) -> Result<bool, String> {
    Ok(repo::load_header(conn)?.is_some_and(|header| header.hello.is_some()))
}

/// Turns Windows Hello on (or replaces its key) for an open vault. The master password is unaffected.
pub fn enable_hello(
    conn: &Connection,
    service: &VaultService,
    secret: &[u8],
    now: Instant,
) -> Result<(), String> {
    let key = service.key(now)?;
    let updated = crypto::set_hello(&header(conn)?, &key, secret)
        .map_err(|e| fail(e, "turning on Windows Hello"))?;
    repo::update_header(conn, &updated)?;
    error_log::report(
        Level::Info,
        "vault",
        "Windows Hello was turned on for the vault",
        "",
    );
    Ok(())
}

/// Turns Windows Hello off. Refused when it is the only way in besides the recovery key.
pub fn disable_hello(
    conn: &Connection,
    service: &VaultService,
    proof: Option<&[u8]>,
    now: Instant,
) -> Result<(), String> {
    let key = service.key(now)?;
    confirm_if_required(conn, proof)?;
    let updated = crypto::remove_hello(&header(conn)?, &key)
        .map_err(|e| fail(e, "turning off Windows Hello"))?;
    repo::update_header(conn, &updated)?;
    // Without Windows Hello there is nothing to ask for each time.
    repo::set_require_hello(conn, false)?;
    error_log::report(
        Level::Info,
        "vault",
        "Windows Hello was turned off for the vault",
        "",
    );
    Ok(())
}
