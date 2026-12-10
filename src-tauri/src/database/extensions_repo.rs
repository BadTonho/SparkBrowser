use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub enabled: bool,
    pub manifest_json: String,
    pub installed_at: i64,
    /// The Chrome Web Store id when the extension was installed from the store (and is kept up to
    /// date from it); `None` for a folder or archive the person picked, even when its manifest has
    /// a `key` that gives it a store id.
    #[serde(default)]
    pub store_id: Option<String>,
}

const COLUMNS: &str =
    "id, name, version, description, path, enabled, manifest_json, installed_at, store_id";

fn from_row(row: &rusqlite::Row) -> rusqlite::Result<ExtensionRecord> {
    Ok(ExtensionRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        version: row.get(2)?,
        description: row.get(3)?,
        path: row.get(4)?,
        enabled: row.get::<_, i32>(5)? != 0,
        manifest_json: row.get(6)?,
        installed_at: row.get(7)?,
        store_id: row.get(8)?,
    })
}

/// The store id older versions left to guess from the folder name: store packages were installed
/// in a folder named after their id. Only used to fill in `store_id` for extensions installed
/// before it was recorded.
fn store_id_of_path(path: &str) -> Option<String> {
    let name = std::path::Path::new(path).file_name()?.to_str()?;
    crate::backup::extensions_restore::is_store_id(name).then(|| name.to_string())
}

pub fn migrate(conn: &Connection) -> Result<(), String> {
    super::migrations::apply(conn, "installed-extensions-v1", |conn| {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS installed_extensions (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                path TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                manifest_json TEXT NOT NULL,
                installed_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_extensions_installed_at ON installed_extensions(installed_at DESC);",
        )
        .map_err(|e| e.to_string())
    })?;
    // Ids Spark took out (uninstalled, or replaced by a new id). Profiles that were closed at the
    // time still hold them, and only these may be removed from a profile: WebView2 also lists its
    // own built-in extensions, which must stay.
    super::migrations::apply(conn, "retired-extensions-v1", |conn| {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS retired_extensions (
                id TEXT PRIMARY KEY,
                retired_at INTEGER NOT NULL
            );",
        )
        .map_err(|e| e.to_string())
    })?;
    // Where an extension came from used to be guessed from its folder name, which mistook a picked
    // folder whose manifest has a `key` for a store extension (and updated it from the store).
    super::migrations::apply(conn, "installed-extensions-store-id-v1", |conn| {
        conn.execute_batch("ALTER TABLE installed_extensions ADD COLUMN store_id TEXT")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String)> = {
            let mut stmt = conn
                .prepare("SELECT id, path FROM installed_extensions")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        for (id, path) in rows {
            if let Some(store_id) = store_id_of_path(&path) {
                conn.execute(
                    "UPDATE installed_extensions SET store_id = ?1 WHERE id = ?2",
                    params![store_id, id],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

/// Records that Spark took extension `id` out, so open and later profiles drop it.
pub fn retire(conn: &Connection, id: &str) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO retired_extensions (id, retired_at) VALUES (?1, ?2)
         ON CONFLICT(id) DO UPDATE SET retired_at = excluded.retired_at",
        params![id, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn retired_ids(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM retired_extensions ORDER BY id")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn save(conn: &Connection, record: &ExtensionRecord) -> Result<(), String> {
    // An extension installed again is no longer retired.
    conn.execute(
        "DELETE FROM retired_extensions WHERE id = ?1",
        params![record.id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO installed_extensions (id, name, version, description, path, enabled, manifest_json, installed_at, store_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET
            store_id = excluded.store_id,
            name = excluded.name,
            version = excluded.version,
            description = excluded.description,
            path = excluded.path,
            enabled = excluded.enabled,
            manifest_json = excluded.manifest_json",
        params![
            record.id,
            record.name,
            record.version,
            record.description,
            record.path,
            record.enabled as i32,
            record.manifest_json,
            record.installed_at,
            record.store_id
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_all(conn: &Connection) -> Result<Vec<ExtensionRecord>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM installed_extensions ORDER BY installed_at ASC"
        ))
        .map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], from_row).map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<ExtensionRecord>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM installed_extensions WHERE id = ?1"
        ))
        .map_err(|e| e.to_string())?;

    let mut rows = stmt.query_map([id], from_row).map_err(|e| e.to_string())?;

    if let Some(row) = rows.next() {
        Ok(Some(row.map_err(|e| e.to_string())?))
    } else {
        Ok(None)
    }
}

pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> Result<(), String> {
    conn.execute(
        "UPDATE installed_extensions SET enabled = ?1 WHERE id = ?2",
        params![enabled as i32, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Uninstalls extension `id` from the database and retires its id.
pub fn delete(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM installed_extensions WHERE id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    retire(conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extensions_crud() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();

        let record = ExtensionRecord {
            id: "ext-1".to_string(),
            name: "Test Extension".to_string(),
            version: "1.0.0".to_string(),
            description: "A test extension".to_string(),
            path: "/path/to/ext".to_string(),
            enabled: true,
            manifest_json: "{}".to_string(),
            installed_at: 1000,
            store_id: Some("cjpalhdlnbpafiamejdnhcphjbkeiagm".to_string()),
        };

        save(&conn, &record).unwrap();

        let loaded = get(&conn, "ext-1").unwrap().unwrap();
        assert_eq!(loaded, record);

        set_enabled(&conn, "ext-1", false).unwrap();
        let loaded = get(&conn, "ext-1").unwrap().unwrap();
        assert!(!loaded.enabled);

        let all = get_all(&conn).unwrap();
        assert_eq!(all.len(), 1);

        delete(&conn, "ext-1").unwrap();
        assert!(get(&conn, "ext-1").unwrap().is_none());
        assert_eq!(retired_ids(&conn).unwrap(), vec!["ext-1".to_string()]);
        // Installing it again takes it off the retired list.
        save(&conn, &record).unwrap();
        assert!(retired_ids(&conn).unwrap().is_empty());
        // The same extension installed again from a picked folder is no longer a store extension.
        let local = ExtensionRecord {
            store_id: None,
            ..record
        };
        save(&conn, &local).unwrap();
        assert_eq!(get(&conn, "ext-1").unwrap().unwrap().store_id, None);
    }

    #[test]
    fn extensions_installed_before_the_store_id_was_recorded_get_it_from_their_folder() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE app_migrations (name TEXT PRIMARY KEY);
             INSERT INTO app_migrations VALUES ('installed-extensions-v1'), ('retired-extensions-v1');
             CREATE TABLE installed_extensions (id TEXT PRIMARY KEY, name TEXT NOT NULL,
                version TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', path TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1, manifest_json TEXT NOT NULL,
                installed_at INTEGER NOT NULL);
             CREATE TABLE retired_extensions (id TEXT PRIMARY KEY, retired_at INTEGER NOT NULL);
             INSERT INTO installed_extensions VALUES
                ('cjpalhdlnbpafiamejdnhcphjbkeiagm', 'Store', '1', '', 'data/extensions/cjpalhdlnbpafiamejdnhcphjbkeiagm', 1, '{}', 1),
                ('aaaabbbbccccddddeeeeffffgggghhhh', 'Local', '1', '', 'data/extensions/local-0123abcd', 1, '{}', 2);",
        )
        .unwrap();
        migrate(&conn).unwrap();
        let all = get_all(&conn).unwrap();
        assert_eq!(
            all[0].store_id.as_deref(),
            Some("cjpalhdlnbpafiamejdnhcphjbkeiagm")
        );
        assert_eq!(all[1].store_id, None);
    }
}
