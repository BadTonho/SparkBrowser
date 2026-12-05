//! Read-only connections to the profile database.
//!
//! Every command shares one read-write connection behind a lock, so a long write (a backup, an
//! import, clearing the history) made every read wait for it, including what the person is waiting
//! for on screen: the history panel, the address suggestions, bookmarks. The database is in WAL
//! mode, where readers do not wait for the writer, so reads that only look get connections of their
//! own here. They are opened read-only and with `query_only`, so a query that tried to write fails
//! instead of writing outside the lock that orders writes.
use rusqlite::{Connection, OpenFlags};
use std::path::PathBuf;

/// Connections kept open between reads. More may be open at once; the extra ones are closed.
const KEEP_OPEN: usize = 2;

pub struct ReadPool {
    path: PathBuf,
    idle: crate::sync::Mutex<Vec<Connection>>,
}

impl ReadPool {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            idle: crate::sync::Mutex::new(Vec::new()),
        }
    }

    /// Runs `read` on a read-only connection.
    pub fn read<T>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let taken = crate::error_log::lock(&self.idle).pop();
        let conn = match taken {
            Some(conn) => conn,
            None => open(&self.path)?,
        };
        let result = read(&conn);
        let mut idle = crate::error_log::lock(&self.idle);
        if idle.len() < KEEP_OPEN {
            idle.push(conn);
        }
        result
    }
}

/// A read-only connection with the settings and SQL functions of the main one.
pub fn open(path: &std::path::Path) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed to open a read-only database connection: {e}"))?;
    conn.execute_batch(
        "PRAGMA busy_timeout = 5000;
         PRAGMA query_only = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -4000;
         PRAGMA mmap_size = 268435456;",
    )
    .map_err(|e| format!("Failed to prepare a read-only database connection: {e}"))?;
    super::command_search_repo::register_functions(&conn)?;
    Ok(conn)
}

/// A migrated profile database in a temporary folder, its read-write connection and a read-only
/// connection to it, as reads get them. Keep all three: a read-only connection to a WAL database
/// needs the writer open, as the browser always has it.
#[cfg(test)]
pub fn test_reader() -> (tempfile::TempDir, Connection, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let writer = super::connection::initialize_profile_database(dir.path()).unwrap();
    // Start-up creates this one after the schema; the reads below use it.
    super::preferences_repo::initialize_preferences_table(&writer).unwrap();
    writer
        .execute(
            "INSERT INTO history (title, url, visited_at) VALUES ('Café', 'https://cafe.test/', 1)",
            [],
        )
        .unwrap();
    let reader = open(&super::connection::database_path(dir.path())).unwrap();
    (dir, writer, reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{
        bookmarks_repo, command_search_repo, downloads_repo, history_repo, notes_repo,
        saved_sessions_repo, site_icons_repo, tab_dividers_repo, tab_groups_repo,
    };

    #[test]
    fn a_read_only_connection_refuses_writes() {
        let (_dir, _writer, conn) = test_reader();
        assert!(conn
            .execute(
                "INSERT INTO history (title, url, visited_at) VALUES ('x', 'https://x.test/', 2)",
                []
            )
            .is_err());
        assert!(conn
            .execute_batch("CREATE TABLE written (id INTEGER)")
            .is_err());
    }

    /// Every read that `executor::read` runs works on a read-only connection: if one of them
    /// started writing, it would fail here instead of in the browser.
    #[test]
    fn the_reads_sent_to_read_only_connections_write_nothing() {
        let (_dir, _writer, conn) = test_reader();
        assert_eq!(
            history_repo::search_history(&conn, 10, "cafe", None)
                .unwrap()
                .len(),
            1
        );
        history_repo::suggest_history(&conn, 10, "caf").unwrap();
        history_repo::estimate_history_bytes(&conn, None).unwrap();
        bookmarks_repo::get_bookmark_data(&conn).unwrap();
        command_search_repo::search(&conn, "café").unwrap();
        assert!(saved_sessions_repo::get(&conn, 1).is_err());
        notes_repo::get(&conn, "https://cafe.test/").unwrap();
        notes_repo::search(&conn, "cafe").unwrap();
        crate::feeds::list(&conn).unwrap();
        crate::feeds::entries(&conn, 1).unwrap();
        tab_dividers_repo::load(&conn).unwrap();
        tab_groups_repo::load(&conn).unwrap();
        let key = site_icons_repo::site_key("https://cafe.test/").unwrap();
        assert!(site_icons_repo::data_url(&conn, &key).is_none());
        downloads_repo::estimate_list_bytes(&conn, None).unwrap();
        downloads_repo::find_path(&conn, 1).unwrap();
    }

    #[test]
    fn connections_are_reused_up_to_the_limit() {
        let (dir, _writer, _conn) = test_reader();
        let pool = ReadPool::new(crate::database::connection::database_path(dir.path()));
        for _ in 0..3 {
            pool.read(|conn| history_repo::search_history(conn, 1, "", None))
                .unwrap();
        }
        assert_eq!(crate::error_log::lock(&pool.idle).len(), 1);
        let failed: Result<(), String> = pool.read(|_| Err("boom".into()));
        assert_eq!(failed.unwrap_err(), "boom");
        assert!(crate::error_log::lock(&pool.idle).len() <= KEEP_OPEN);
    }
}
