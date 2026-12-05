//! When the password vault may leave this computer. The vault is encrypted with the master password,
//! but a copy outside the computer can be attacked offline for as long as anyone likes, so its safety
//! would rest on that one password. It therefore leaves only when the person asked for it **and** the
//! copy is encrypted again with the separate backup password:
//!
//! - backup files saved with **Save backup** and GitHub backups carry it only with
//!   [`include_in_files`] on (off by default);
//! - sync (folder, WebDAV, Google Drive) carries it only while the `vault` group is chosen (not by
//!   default) and backup encryption is on: [`sync_groups`] removes the group otherwise.
//!
//! Local backups in Spark's own data folder keep it: they never leave the computer, and the copy made
//! before a restore must be able to bring the vault back.
use super::{encryption, model::RestoreGroup};
use crate::database::preferences_repo as prefs;
use rusqlite::Connection;

/// Whether the person chose to put the vault in backup files and GitHub backups.
pub fn include_in_files(conn: &Connection) -> Result<bool, String> {
    prefs::load_bool(conn, prefs::BACKUP_INCLUDE_VAULT_KEY)
}

/// Turns the choice on or off. Turning it on needs backup encryption, so the choice never reads as
/// on while nothing would be sent.
pub fn set_include_in_files(conn: &Connection, include: bool) -> Result<(), String> {
    if !include {
        return prefs::remove(conn, prefs::BACKUP_INCLUDE_VAULT_KEY);
    }
    if !encryption::enabled(conn)? {
        return Err("backup.vault_needs_encryption".into());
    }
    prefs::store(conn, prefs::BACKUP_INCLUDE_VAULT_KEY, "true")
}

/// Whether a backup file or a GitHub backup written now carries the vault.
pub fn files_carry_vault(conn: &Connection) -> Result<bool, String> {
    Ok(include_in_files(conn)? && encryption::enabled(conn)?)
}

/// The groups sync really sends and accepts: the chosen ones, without the vault while backup
/// encryption is off. A choice saved before this rule (the vault was synced by default) is kept, so
/// it applies again as soon as encryption is turned on.
pub fn sync_groups(conn: &Connection, chosen: Vec<RestoreGroup>) -> Vec<RestoreGroup> {
    let encrypted = encryption::enabled(conn).unwrap_or_else(|error| {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "backup",
            "could not read whether backups are encrypted; the vault is left out of sync",
            &error,
        );
        false
    });
    if encrypted {
        chosen
    } else {
        chosen
            .into_iter()
            .filter(|group| *group != RestoreGroup::Vault)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        prefs::initialize_preferences_table(&conn).unwrap();
        conn
    }

    fn encrypt(conn: &Connection, on: bool) {
        if on {
            prefs::store(conn, prefs::BACKUP_ENCRYPTION_KEY, "true").unwrap();
        } else {
            prefs::remove(conn, prefs::BACKUP_ENCRYPTION_KEY).unwrap();
        }
    }

    #[test]
    fn files_carry_the_vault_only_when_asked_and_encrypted() {
        let conn = conn();
        assert!(!files_carry_vault(&conn).unwrap(), "off by default");
        assert_eq!(
            set_include_in_files(&conn, true).unwrap_err(),
            "backup.vault_needs_encryption"
        );
        encrypt(&conn, true);
        assert!(!files_carry_vault(&conn).unwrap(), "encrypted, not asked");
        set_include_in_files(&conn, true).unwrap();
        assert!(files_carry_vault(&conn).unwrap());
        encrypt(&conn, false);
        assert!(
            !files_carry_vault(&conn).unwrap(),
            "turning encryption off keeps the vault home"
        );
        assert!(include_in_files(&conn).unwrap(), "the choice is kept");
        set_include_in_files(&conn, false).unwrap();
        assert!(!include_in_files(&conn).unwrap());
    }

    #[test]
    fn sync_sends_the_vault_only_while_backups_are_encrypted() {
        let conn = conn();
        let chosen = vec![RestoreGroup::Bookmarks, RestoreGroup::Vault];
        assert_eq!(
            sync_groups(&conn, chosen.clone()),
            [RestoreGroup::Bookmarks]
        );
        encrypt(&conn, true);
        assert_eq!(sync_groups(&conn, chosen.clone()), chosen);
    }
}
