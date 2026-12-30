use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: i64,
    pub file_name: String,
    pub url: String,
    pub save_path: String,
    pub status: String,
    pub created_at: i64,
}

fn current_unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn record_download(
    conn: &Connection,
    file_name: &str,
    url: &str,
    save_path: &str,
    status: &str,
) -> Result<Vec<DownloadItem>, String> {
    let now = current_unix_timestamp();
    conn.execute(
        "INSERT INTO downloads (file_name, url, save_path, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![file_name, url, save_path, status, now],
    )
    .map_err(|e| format!("Failed to record download: {}", e))?;

    list_downloads(conn)
}

pub fn list_downloads(conn: &Connection) -> Result<Vec<DownloadItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, file_name, url, save_path, status, created_at
             FROM downloads
             ORDER BY created_at DESC, id DESC
             LIMIT 50",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(DownloadItem {
                id: row.get(0)?,
                file_name: row.get(1)?,
                url: row.get(2)?,
                save_path: row.get(3)?,
                status: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// Return exactly the jobs removed so the live queue cannot re-save them on exit.
/// The completion date takes precedence over the start date of a long transfer.
pub fn clear_downloads(
    tx: &rusqlite::Transaction<'_>,
    cutoff: Option<i64>,
    protected: &std::collections::HashSet<String>,
) -> Result<Vec<String>, String> {
    let mut query = tx
        .prepare(
            "SELECT j.id,json_extract(j.document,'$.task.status')
         FROM download_jobs j LEFT JOIN downloads d ON d.task_id=j.id
         WHERE ?1 IS NULL OR COALESCE(d.created_at,
           CASE WHEN json_extract(j.document,'$.task.created_at') >= 1000000000000
             THEN json_extract(j.document,'$.task.created_at') / 1000 END) < ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([cutoff], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut removed = Vec::new();
    for row in rows {
        let (id, status) = row.map_err(|e| e.to_string())?;
        if crate::downloads::model::finished_status(&status) && !protected.contains(&id) {
            removed.push(id);
        }
    }
    let mut delete = tx
        .prepare_cached("DELETE FROM download_jobs WHERE id=?1")
        .map_err(|e| e.to_string())?;
    for id in &removed {
        delete.execute([id]).map_err(|e| e.to_string())?;
    }
    tx.execute(
        "DELETE FROM downloads WHERE ?1 IS NULL OR created_at < ?1",
        [cutoff],
    )
    .map_err(|e| format!("Failed to clear downloads: {e}"))?;
    Ok(removed)
}

/// Bytes the download list takes (not the files, which stay on the disk), for the records before `cutoff`.
pub fn estimate_list_bytes(conn: &Connection, cutoff: Option<i64>) -> Result<u64, String> {
    conn.query_row(
        "SELECT COALESCE(SUM(LENGTH(file_name) + LENGTH(url) + LENGTH(save_path) + 32), 0) FROM downloads WHERE created_at < ?1",
        [cutoff.unwrap_or(i64::MAX)],
        |row| row.get::<_, i64>(0),
    )
    .map(|bytes| bytes.max(0) as u64)
    .map_err(|e| e.to_string())
}

pub fn find_path(conn: &Connection, id: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT save_path FROM downloads WHERE id = ?1 AND status = 'Completed'",
        [id],
        |row| row.get(0),
    )
    .optional()
    .map_err(|_| "downloads.error".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clearing_joins_the_queue_transaction_and_respects_age_and_resumability() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE downloads(task_id TEXT,created_at INTEGER);
            CREATE TABLE download_jobs(id TEXT PRIMARY KEY,document TEXT);
            INSERT INTO downloads VALUES('a',1600000000),('b',1800000000),(NULL,1600000000);",
        )
        .unwrap();
        for (id, status) in [
            ("a", "Completed"),
            ("b", "Completed"),
            ("c", "Cancelled"),
            ("d", "Interrupted"),
            ("e", "Paused"),
            ("f", "RestartRequired"),
            ("g", "Failed"),
            ("h", "Downloading"),
        ] {
            db.execute("INSERT INTO download_jobs VALUES(?1,json_object('task',json_object('status',?2,'created_at',1600000000000)))",params![id,status]).unwrap();
        }
        let tx = db.unchecked_transaction().unwrap();
        assert_eq!(
            clear_downloads(&tx, None, &Default::default())
                .unwrap()
                .len(),
            4
        );
        tx.rollback().unwrap();
        let tx = db.unchecked_transaction().unwrap();
        let mut ids = clear_downloads(&tx, Some(1700000000), &Default::default()).unwrap();
        ids.sort();
        assert_eq!(ids, ["a", "c", "g"]);
        tx.commit().unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM downloads", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM download_jobs", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            5
        );
    }
}
