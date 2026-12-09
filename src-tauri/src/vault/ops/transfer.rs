//! Importing passwords from a file and exporting them in plain text.
use super::{fail, new_id};
use crate::database::vault_repo as repo;
use crate::error_log::{self, Level};
use crate::vault::crypto;
use crate::vault::model::{EntryData, MAX_ENTRIES};
use crate::vault::service::VaultService;
use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::time::Instant;
use zeroize::Zeroizing;

/// What an import did with the rows of a file.
#[derive(Debug, Serialize, PartialEq)]
pub struct ImportResult {
    pub imported: usize,
    /// Already in the vault (same address, user name and password).
    pub duplicates: usize,
    /// Rows left out: unreadable, or the vault is full.
    pub skipped: usize,
}

/// Adds the entries of an import. Ones already in the vault are not added twice, and the vault never
/// grows past its limit. All of it is stored or none of it.
pub fn import_entries(
    conn: &Connection,
    service: &VaultService,
    entries: Vec<EntryData>,
    timestamp: i64,
    now: Instant,
) -> Result<ImportResult, String> {
    let key = service.key(now)?;
    // Duplicates are found by a digest of address, user name and password, so no plain copy of every
    // password stays in memory for the length of the import.
    let identity = |entry: &EntryData| -> [u8; 32] {
        let mut hasher = Sha256::new();
        for part in [
            Zeroizing::new(entry.url.to_lowercase()),
            Zeroizing::new(entry.username.to_lowercase()),
        ] {
            hasher.update(part.as_bytes());
            hasher.update([0]);
        }
        hasher.update(entry.password.as_bytes());
        hasher.finalize().into()
    };
    let mut known: HashSet<[u8; 32]> = HashSet::new();
    for row in repo::rows(conn)? {
        match crypto::open_entry(&key, &row.id, &row.blob)
            .ok()
            .and_then(|plain| serde_json::from_slice::<EntryData>(&plain).ok())
        {
            Some(data) => {
                known.insert(identity(&data));
            }
            None => {
                error_log::report(
                    Level::Error,
                    "vault",
                    "an existing vault entry could not be decrypted during CSV import",
                    &row.id,
                );
            }
        }
    }
    let mut count = repo::count(conn)?;
    let mut result = ImportResult {
        imported: 0,
        duplicates: 0,
        skipped: 0,
    };
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    for entry in entries {
        if entry.validate().is_err() {
            result.skipped += 1;
        } else if !known.insert(identity(&entry)) {
            result.duplicates += 1;
        } else if count >= MAX_ENTRIES {
            result.skipped += 1;
        } else {
            let id = new_id()?;
            let plain = Zeroizing::new(serde_json::to_vec(&entry).map_err(|e| e.to_string())?);
            let blob = crypto::seal_entry(&key, &id, &plain)
                .map_err(|e| fail(e, "importing vault entries"))?;
            repo::put(&tx, &id, &blob, timestamp)?;
            count += 1;
            result.imported += 1;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    error_log::report(
        Level::Info,
        "vault",
        &format!(
            "{} passwords were imported from a file ({} already there, {} left out)",
            result.imported, result.duplicates, result.skipped
        ),
        "",
    );
    Ok(result)
}

/// Every entry in plain text, for an export the person confirmed. The second value counts entries that
/// could not be decrypted (damaged data), which are left out.
pub fn export_entries(
    conn: &Connection,
    service: &VaultService,
    now: Instant,
) -> Result<(Vec<EntryData>, usize), String> {
    let key = service.key(now)?;
    let (mut entries, mut unreadable) = (Vec::new(), 0);
    for row in repo::rows(conn)? {
        match crypto::open_entry(&key, &row.id, &row.blob)
            .ok()
            .and_then(|plain| serde_json::from_slice::<EntryData>(&plain).ok())
        {
            Some(data) => entries.push(data),
            None => {
                unreadable += 1;
                error_log::report(
                    Level::Error,
                    "vault",
                    "a vault entry could not be decrypted for the export",
                    &format!("entry id {}", row.id),
                );
            }
        }
    }
    entries.sort_by_key(|entry| entry.title.to_lowercase());
    Ok((entries, unreadable))
}
