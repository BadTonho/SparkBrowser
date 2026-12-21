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

pub fn clear_downloads(conn: &Connection) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    super::download_jobs_repo::clear_finished(&tx)?;
    tx.execute("DELETE FROM downloads", [])
        .map_err(|e| format!("Failed to clear downloads: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Age of the finished download with this task id (Unix time it was recorded), if it has a record.
pub fn recorded_at(conn: &Connection, task_id: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT created_at FROM downloads WHERE task_id = ?1",
        [task_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// Removes the records from before `cutoff` (a Unix time), including the ones from before downloads had a task id.
pub fn clear_downloads_before(conn: &Connection, cutoff: i64) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    super::download_jobs_repo::clear_finished_before(&tx, cutoff)?;
    tx.execute("DELETE FROM downloads WHERE created_at < ?1", [cutoff])
        .map_err(|e| format!("Failed to clear old downloads: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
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
