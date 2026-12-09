//! The entries of an open vault: the list, one entry in full after a proof, and saving or deleting one.
use super::{confirm_hello, fail, new_id, verify_password};
use crate::database::vault_repo as repo;
use crate::error_log::{self, Level};
use crate::vault::crypto::{self, CryptoError};
use crate::vault::model::{valid_id, EntryData, Revealed, Summary, MAX_ENTRIES};
use crate::vault::service::VaultService;
use rusqlite::Connection;
use serde::Serialize;
use std::time::Instant;
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug, Serialize, PartialEq)]
pub struct Listing {
    pub entries: Vec<Summary>,
    /// Entries that could not be decrypted (damaged data); the rest still open.
    pub unreadable: usize,
}

pub fn list(conn: &Connection, service: &VaultService, now: Instant) -> Result<Listing, String> {
    let key = service.key(now)?;
    let mut entries = Vec::new();
    let mut unreadable = 0;
    for row in repo::rows(conn)? {
        match crypto::open_entry(&key, &row.id, &row.blob)
            .ok()
            .and_then(|plain| serde_json::from_slice::<EntryData>(&plain).ok())
        {
            Some(data) => entries.push(data.summary(&row.id, row.updated_at)),
            None => {
                unreadable += 1;
                error_log::report(
                    Level::Error,
                    "vault",
                    "a vault entry could not be decrypted",
                    &format!("entry id {}", row.id),
                );
            }
        }
    }
    entries.sort_by_key(|entry| entry.title.to_lowercase());
    Ok(Listing {
        entries,
        unreadable,
    })
}

/// What the person used to prove who they are before a password is shown.
pub enum Proof<'a> {
    /// The master password, typed.
    Password(&'a str),
    /// The secret Windows Hello produced after PIN, fingerprint or face.
    Hello(&'a [u8]),
}

/// Checks a proof before a password is shown. When the vault asks for Windows Hello each time, a typed
/// master password is not enough. A wrong master password counts toward the brake.
pub fn confirm_reveal(
    conn: &Connection,
    service: &VaultService,
    proof: Proof<'_>,
    now: Instant,
) -> Result<(), String> {
    match proof {
        Proof::Password(password) => {
            if repo::require_hello(conn)? {
                return Err("vault.hello_required".into());
            }
            verify_password(conn, service, password, now).map(|_| ())
        }
        Proof::Hello(secret) => {
            service.key(now)?;
            confirm_hello(conn, secret)
        }
    }
}

/// Shows one entry in full, but only after the person proved who they are (every time, not once per
/// unlock). Its password may then be copied by id for a short while (`VaultService::reveal_granted`).
pub fn reveal_confirmed(
    conn: &Connection,
    service: &VaultService,
    id: &str,
    proof: Proof<'_>,
    now: Instant,
) -> Result<Revealed, String> {
    confirm_reveal(conn, service, proof, now)?;
    let revealed = reveal(conn, service, id, now)?;
    service.grant_reveal(&revealed.id, now);
    Ok(revealed)
}

/// Whether the password of `id` may be copied by id without a new proof: only when that entry was just
/// shown after one. Copying is otherwise as guarded as showing; when Windows Hello is asked each time,
/// the command checks that proof instead.
pub fn copy_allowed(service: &VaultService, id: &str, now: Instant) -> Result<(), String> {
    service.key(now)?;
    if service.reveal_granted(id, now) {
        Ok(())
    } else {
        error_log::report(
            Level::Info,
            "vault",
            "copying a password was refused: the entry was not shown after a proof just before",
            "",
        );
        Err("vault.confirm_required".into())
    }
}

pub fn reveal(
    conn: &Connection,
    service: &VaultService,
    id: &str,
    now: Instant,
) -> Result<Revealed, String> {
    let key = service.key(now)?;
    if !valid_id(id) {
        return Err("vault.not_found".into());
    }
    let row = repo::row(conn, id)?.ok_or("vault.not_found")?;
    let plain = crypto::open_entry(&key, &row.id, &row.blob)
        .map_err(|e| fail(e, "reading a vault entry"))?;
    let data: EntryData = serde_json::from_slice(&plain)
        .map_err(|_| fail(CryptoError::Corrupt, "reading a vault entry"))?;
    Ok(Revealed {
        id: row.id,
        data,
        updated_at: row.updated_at,
    })
}

/// Only the password of one entry, for copying it from the backend (it never reaches the interface).
pub fn password(
    conn: &Connection,
    service: &VaultService,
    id: &str,
    now: Instant,
) -> Result<Zeroizing<String>, String> {
    let mut revealed = reveal(conn, service, id, now)?;
    let password = Zeroizing::new(std::mem::take(&mut revealed.data.password));
    revealed.data.notes.zeroize();
    revealed.data.totp.zeroize();
    Ok(password)
}

/// Adds an entry (`id` is None) or replaces one.
pub fn save(
    conn: &Connection,
    service: &VaultService,
    id: Option<&str>,
    data: &EntryData,
    timestamp: i64,
    now: Instant,
) -> Result<Summary, String> {
    let key = service.key(now)?;
    data.validate()?;
    let id = match id {
        Some(id) => {
            if !valid_id(id) || repo::row(conn, id)?.is_none() {
                return Err("vault.not_found".into());
            }
            id.to_string()
        }
        None => {
            if repo::count(conn)? >= MAX_ENTRIES {
                return Err("vault.full".into());
            }
            new_id()?
        }
    };
    let plain = Zeroizing::new(serde_json::to_vec(data).map_err(|e| e.to_string())?);
    let blob =
        crypto::seal_entry(&key, &id, &plain).map_err(|e| fail(e, "saving a vault entry"))?;
    repo::put(conn, &id, &blob, timestamp)?;
    Ok(data.summary(&id, timestamp))
}

pub fn delete(
    conn: &Connection,
    service: &VaultService,
    id: &str,
    now: Instant,
) -> Result<(), String> {
    service.key(now)?;
    if !valid_id(id) || !repo::delete(conn, id)? {
        return Err("vault.not_found".into());
    }
    Ok(())
}
