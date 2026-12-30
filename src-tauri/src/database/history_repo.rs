use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Minimum seconds between automatic history-retention prunes triggered by `record_visit`.
const PRUNE_INTERVAL_SECS: i64 = 1_800;
static LAST_AUTO_PRUNE: AtomicI64 = AtomicI64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRetention {
    OneMonth,
    ThreeMonths,
    SixMonths,
    TwelveMonths,
    Always,
    Never,
}

impl HistoryRetention {
    pub fn from_preference(value: Option<String>) -> Self {
        match value.as_deref() {
            Some("one_month") => Self::OneMonth,
            Some("six_months") => Self::SixMonths,
            Some("twelve_months") => Self::TwelveMonths,
            Some("always") => Self::Always,
            Some("never") => Self::Never,
            _ => Self::ThreeMonths,
        }
    }

    pub fn months(self) -> Option<u32> {
        match self {
            Self::OneMonth => Some(1),
            Self::ThreeMonths => Some(3),
            Self::SixMonths => Some(6),
            Self::TwelveMonths => Some(12),
            Self::Always | Self::Never => None,
        }
    }

    pub fn from_months(months: u64) -> Self {
        match months {
            1 => Self::OneMonth,
            6 => Self::SixMonths,
            12 => Self::TwelveMonths,
            0 => Self::Always,
            u64::MAX => Self::Never,
            _ => Self::ThreeMonths,
        }
    }

    pub fn state_value(self) -> u64 {
        if self == Self::Never {
            u64::MAX
        } else {
            u64::from(self.months().unwrap_or(0))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub visited_at: i64,
    /// How many recent visits this address had; only set by [`suggest_history`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visits: Option<u32>,
}

/// How many of the latest matching visits [`suggest_history`] groups. It bounds the work for a
/// common word, which matches almost every visit, and is far more than the sites a list shows.
const SUGGESTION_WINDOW: i64 = 2_000;

#[derive(Debug, Clone, Deserialize)]
pub struct HistoryCursor {
    pub visited_at: i64,
    pub id: i64,
}

pub fn current_unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn record_visit(
    conn: &Connection,
    title: &str,
    url: &str,
    retention: HistoryRetention,
) -> Result<(), String> {
    if retention == HistoryRetention::Never || url.trim().is_empty() || url.starts_with("about:") {
        return Ok(());
    }

    let now = current_unix_timestamp();
    let last = LAST_AUTO_PRUNE.load(Ordering::Relaxed);
    if now.saturating_sub(last) >= PRUNE_INTERVAL_SECS
        && LAST_AUTO_PRUNE
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        prune_expired(conn, retention, now)?;
    }
    conn.prepare_cached("INSERT INTO history (title, url, visited_at) VALUES (?1, ?2, ?3)")
        .map_err(|e| format!("Failed to record history visit: {}", e))?
        .execute(params![title, url, now])
        .map_err(|e| format!("Failed to record history visit: {}", e))?;

    Ok(())
}

/// Gives the latest visit of an address the page's title. The title can arrive after the page has
/// finished loading (WebKitGTK), when the visit was already recorded with the tab's previous title.
pub fn retitle_latest_visit(conn: &Connection, url: &str, title: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Ok(());
    }
    conn.prepare_cached(
        "UPDATE history SET title = ?1 WHERE id = \
         (SELECT id FROM history WHERE url = ?2 ORDER BY visited_at DESC, id DESC LIMIT 1) \
         AND title IS NOT ?1",
    )
    .map_err(|e| format!("Failed to update the title of a history visit: {e}"))?
    .execute(params![title, url])
    .map_err(|e| format!("Failed to update the title of a history visit: {e}"))?;
    Ok(())
}

pub fn prune_expired(
    conn: &Connection,
    retention: HistoryRetention,
    now: i64,
) -> Result<(), String> {
    let Some(months) = retention.months() else {
        return Ok(());
    };
    let cutoff = now.saturating_sub(i64::from(months) * 30 * 24 * 60 * 60);
    conn.prepare_cached("DELETE FROM history WHERE visited_at < ?1")
        .map_err(|e| format!("Failed to prune browsing history: {e}"))?
        .execute([cutoff])
        .map_err(|e| format!("Failed to prune browsing history: {e}"))?;
    Ok(())
}

pub fn get_recent_history(conn: &Connection, limit: usize) -> Result<Vec<HistoryEntry>, String> {
    search_history(conn, limit, "", None)
}

/// `query` as a `LIKE` pattern that matches it literally anywhere, with `!` as the escape.
fn like_pattern(query: &str) -> String {
    format!(
        "%{}%",
        query
            .trim()
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_")
    )
}

/// The addresses of the latest visits that match `query`, one row per address (its latest visit)
/// with how many of those visits it had, most recent first. Suggestion lists use it: one site
/// visited many times no longer fills the list, and the visit count reaches the ranking.
pub fn suggest_history(
    conn: &Connection,
    limit: usize,
    query: &str,
) -> Result<Vec<HistoryEntry>, String> {
    // With a single max() aggregate, SQLite takes the other columns from the row that has it.
    let mut stmt = conn
        .prepare_cached(
            "SELECT id, title, url, MAX(visited_at) AS last, COUNT(*)
             FROM (
                 SELECT id, title, url, visited_at
                 FROM history
                 WHERE (?2 = '%%' OR title LIKE ?2 ESCAPE '!' OR url LIKE ?2 ESCAPE '!')
                 ORDER BY visited_at DESC, id DESC
                 LIMIT ?3
             )
             GROUP BY url
             ORDER BY last DESC, id DESC
             LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![
                limit.clamp(1, 200) as i64,
                like_pattern(query),
                SUGGESTION_WINDOW
            ],
            |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    url: row.get(2)?,
                    visited_at: row.get(3)?,
                    visits: Some(row.get(4)?),
                })
            },
        )
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// The web addresses visited most since `since`, each with the title of its latest visit.
pub fn most_visited(
    conn: &Connection,
    since: i64,
    limit: usize,
) -> Result<Vec<(String, String)>, String> {
    // With a single max() aggregate, SQLite takes the title from the row that has it.
    let mut stmt = conn
        .prepare_cached(
            "SELECT title, url, MAX(visited_at) AS last, COUNT(*) AS visits
             FROM history
             WHERE visited_at >= ?1 AND (url LIKE 'http://%' OR url LIKE 'https://%')
             GROUP BY url
             ORDER BY visits DESC, last DESC, url
             LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![since, limit.clamp(1, 200) as i64], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

// A nullable cursor in an OR forces SQLite to scan from the newest row.
const HISTORY_FIRST: &str = "SELECT id,title,url,visited_at FROM history
    WHERE (?2 = '%%' OR title LIKE ?2 ESCAPE '!' OR url LIKE ?2 ESCAPE '!')
    ORDER BY visited_at DESC,id DESC LIMIT ?1";
const HISTORY_NEXT: &str = "SELECT id,title,url,visited_at FROM history
    WHERE (visited_at,id) < (?3,?4)
    AND (?2 = '%%' OR title LIKE ?2 ESCAPE '!' OR url LIKE ?2 ESCAPE '!')
    ORDER BY visited_at DESC,id DESC LIMIT ?1";

pub fn search_history(
    conn: &Connection,
    limit: usize,
    query: &str,
    before: Option<&HistoryCursor>,
) -> Result<Vec<HistoryEntry>, String> {
    let pattern = like_pattern(query);
    let sql = if before.is_some() {
        HISTORY_NEXT
    } else {
        HISTORY_FIRST
    };
    let count = limit.clamp(1, 200) as i64;
    let mut stmt = conn.prepare_cached(sql).map_err(|e| e.to_string())?;
    let map = |row: &rusqlite::Row<'_>| {
        Ok(HistoryEntry {
            id: row.get(0)?,
            title: row.get(1)?,
            url: row.get(2)?,
            visited_at: row.get(3)?,
            visits: None,
        })
    };
    let rows = match before {
        Some(cursor) => stmt.query_map(params![count, pattern, cursor.visited_at, cursor.id], map),
        None => stmt.query_map(params![count, pattern], map),
    }
    .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

pub fn clear_all_history(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM history", [])
        .map_err(|e| format!("Failed to clear history: {}", e))?;
    Ok(())
}

/// The Unix time `days` days ago: what is older than that is "older than `days` days".
pub fn days_ago(days: u32) -> i64 {
    current_unix_timestamp() - i64::from(days) * 86_400
}

/// Bytes the history takes that a cleaning would free: the visits, the recently closed tabs and, when the
/// whole history goes (no `cutoff`), the saved site icons. A row counts its text plus a small fixed overhead.
pub fn estimate_history_bytes(conn: &Connection, cutoff: Option<i64>) -> Result<u64, String> {
    let sum = |sql: &str| -> Result<i64, String> {
        conn.query_row(sql, [cutoff.unwrap_or(i64::MAX)], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|e| e.to_string())
    };
    let mut total = sum("SELECT COALESCE(SUM(LENGTH(title) + LENGTH(url) + 24), 0) FROM history WHERE visited_at < ?1")?
        + sum("SELECT COALESCE(SUM(LENGTH(url) + LENGTH(title) + LENGTH(workspace_name) + 32), 0) FROM closed_tabs WHERE closed_at < ?1")?;
    if cutoff.is_none() {
        total += sum(
            "SELECT COALESCE(SUM(LENGTH(site_key) + LENGTH(png)), 0) FROM site_icons WHERE ?1 = ?1",
        )?;
    }
    Ok(total.max(0) as u64)
}

/// Clears only what is older than `cutoff` (a Unix time): the visits and the recently closed tabs.
/// Site icons stay, since newer visits may still use them. Caller owns the transaction.
pub fn clear_history_older_than(conn: &Connection, cutoff: i64) -> Result<(), String> {
    conn.execute("DELETE FROM history WHERE visited_at < ?1", [cutoff])
        .map_err(|e| format!("Failed to clear old history: {}", e))?;
    crate::database::closed_tabs_repo::clear_before(conn, cutoff)
}

/// Most visits one request can delete (a selection in the history panel).
pub const MAX_DELETE: usize = 2000;

/// Deletes the given visits. Caller owns the transaction. Returns how many rows went.
pub fn delete_entries(conn: &Connection, ids: &[i64]) -> Result<usize, String> {
    if ids.len() > MAX_DELETE {
        return Err("history.too_many_entries".into());
    }
    let mut stmt = conn
        .prepare_cached("DELETE FROM history WHERE id = ?1")
        .map_err(|e| e.to_string())?;
    let mut removed = 0;
    for id in ids {
        removed += stmt
            .execute([id])
            .map_err(|e| format!("Failed to delete history entry {id}: {e}"))?;
    }
    Ok(removed)
}

/// Caller owns the transaction so all local browsing history clears together.
pub fn clear_history_data(conn: &Connection) -> Result<(), String> {
    clear_all_history(conn)?;
    crate::database::site_icons_repo::clear(conn)?;
    crate::database::closed_tabs_repo::clear(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_visited_counts_recent_web_visits_per_address() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER);
             INSERT INTO history (title, url, visited_at) VALUES
             ('Old name', 'https://a.example/', 100), ('A', 'https://a.example/', 200),
             ('B', 'https://b.example/', 300),
             ('Local', 'spark://settings', 300), ('Local', 'spark://settings', 301),
             ('Past', 'https://c.example/', 1), ('Past', 'https://c.example/', 2),
             ('Past', 'https://c.example/', 3);",
        )
        .unwrap();
        assert_eq!(
            most_visited(&conn, 50, 5).unwrap(),
            vec![
                ("A".to_string(), "https://a.example/".to_string()),
                ("B".to_string(), "https://b.example/".to_string()),
            ]
        );
        assert_eq!(most_visited(&conn, 50, 1).unwrap().len(), 1);
    }

    #[test]
    fn a_late_title_renames_only_the_latest_visit_of_the_address() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER);
             INSERT INTO history VALUES (1, 'Old', 'https://a.test/', 10), (2, 'New tab', 'https://a.test/', 20),
             (3, 'New tab', 'https://b.test/', 30);",
        )
        .unwrap();
        retitle_latest_visit(&conn, "https://a.test/", "Page A").unwrap();
        retitle_latest_visit(&conn, "https://b.test/", "  ").unwrap();
        let titles: Vec<String> = conn
            .prepare("SELECT title FROM history ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(titles, ["Old", "Page A", "New tab"]);
    }

    #[test]
    fn deleting_entries_removes_only_the_chosen_visits() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER);
             INSERT INTO history VALUES (1, 'a', 'https://a.test', 10), (2, 'b', 'https://b.test', 20), (3, 'c', 'https://c.test', 30);",
        )
        .unwrap();
        assert_eq!(delete_entries(&conn, &[1, 3, 99]).unwrap(), 2);
        let left: Vec<i64> = conn
            .prepare("SELECT id FROM history")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(left, [2]);
        assert!(delete_entries(&conn, &vec![1; MAX_DELETE + 1]).is_err());
    }
    #[test]
    fn suggestions_list_each_address_once_with_its_latest_visit_and_count() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT NOT NULL,url TEXT NOT NULL,visited_at INTEGER NOT NULL);
             INSERT INTO history(title,url,visited_at) VALUES
               ('Old title','https://a.test/',1),('Mail','https://mail.test/',2),
               ('New title','https://a.test/',3),('Other','https://b.test/',4),
               ('Newest','https://a.test/',5),('100% off','https://shop.test/',6);",
        )
        .unwrap();
        let all = suggest_history(&conn, 10, "").unwrap();
        let rows: Vec<_> = all
            .iter()
            .map(|e| (e.url.as_str(), e.title.as_str(), e.visits))
            .collect();
        assert_eq!(
            rows,
            [
                ("https://shop.test/", "100% off", Some(1)),
                ("https://a.test/", "Newest", Some(3)),
                ("https://b.test/", "Other", Some(1)),
                ("https://mail.test/", "Mail", Some(1)),
            ]
        );
        assert_eq!(suggest_history(&conn, 1, "").unwrap().len(), 1);
        let found = suggest_history(&conn, 10, "title").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].title.as_str(), found[0].visits),
            ("New title", Some(2))
        );
        // `%` is matched literally, not as a wildcard.
        assert_eq!(
            suggest_history(&conn, 10, "0% o").unwrap()[0].url,
            "https://shop.test/"
        );
        assert!(suggest_history(&conn, 10, "%x").unwrap().is_empty());
        // The visit count stays out of the plain history list.
        assert!(
            serde_json::to_string(&search_history(&conn, 1, "", None).unwrap())
                .is_ok_and(|json| !json.contains("visits"))
        );
    }
    #[test]
    fn the_estimate_counts_only_what_a_cleaning_would_remove() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT NOT NULL,url TEXT NOT NULL,visited_at INTEGER NOT NULL); CREATE TABLE closed_tabs(id INTEGER PRIMARY KEY, url TEXT NOT NULL, title TEXT NOT NULL, workspace_name TEXT NOT NULL, closed_at INTEGER NOT NULL); CREATE TABLE site_icons(site_key TEXT PRIMARY KEY, png BLOB NOT NULL, updated_at INTEGER NOT NULL);").unwrap();
        let now = current_unix_timestamp();
        conn.execute(
            "INSERT INTO history(title,url,visited_at) VALUES('ab','cde',?1),('ab','cde',?2)",
            params![now - 86_400, now - 30 * 86_400],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO site_icons(site_key,png,updated_at) VALUES('k', x'00010203', 0)",
            [],
        )
        .unwrap();
        let row = (2 + 3 + 24) as u64;
        assert_eq!(
            estimate_history_bytes(&conn, Some(days_ago(5))).unwrap(),
            row,
            "only the old visit, and no icons"
        );
        assert_eq!(
            estimate_history_bytes(&conn, None).unwrap(),
            2 * row + 1 + 4,
            "everything, with the saved icons"
        );
        assert_eq!(
            estimate_history_bytes(&conn, Some(days_ago(90))).unwrap(),
            0
        );
    }

    #[test]
    fn clearing_by_age_keeps_the_newer_visits() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT NOT NULL,url TEXT NOT NULL,visited_at INTEGER NOT NULL); CREATE TABLE closed_tabs(id INTEGER PRIMARY KEY, closed_at INTEGER NOT NULL);").unwrap();
        let now = current_unix_timestamp();
        for (title, age_days) in [("fresh", 1), ("middle", 7), ("old", 30)] {
            conn.execute(
                "INSERT INTO history(title,url,visited_at) VALUES(?1,'https://example.test/',?2)",
                params![title, now - age_days * 86_400],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO closed_tabs(closed_at) VALUES(?1),(?2)",
            params![now - 86_400, now - 30 * 86_400],
        )
        .unwrap();
        clear_history_older_than(&conn, days_ago(5)).unwrap();
        let left: Vec<String> = conn
            .prepare("SELECT title FROM history ORDER BY visited_at DESC")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(left, ["fresh"]);
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM closed_tabs", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn never_preserves_existing_visits_and_does_not_record_new_ones() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT NOT NULL,url TEXT NOT NULL,visited_at INTEGER NOT NULL); INSERT INTO history(title,url,visited_at) VALUES('old','https://example.test/',1);").unwrap();
        prune_expired(&conn, HistoryRetention::Never, current_unix_timestamp()).unwrap();
        record_visit(
            &conn,
            "new",
            "https://new.example/",
            HistoryRetention::Never,
        )
        .unwrap();
        assert_eq!(get_recent_history(&conn, 10).unwrap().len(), 1);
        assert_eq!(
            HistoryRetention::from_months(HistoryRetention::Never.state_value()),
            HistoryRetention::Never
        );
        assert_eq!(
            HistoryRetention::from_preference(Some("never".into())),
            HistoryRetention::Never
        );
    }
    #[test]
    fn searches_older_visits_and_paginates_equal_timestamps_without_duplicates() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER); CREATE INDEX idx_history_recent ON history(visited_at DESC, id DESC);").unwrap();
        for id in 1..=300 {
            conn.execute(
                "INSERT INTO history VALUES (?1, ?2, 'https://example.test', 100)",
                params![
                    id,
                    if id == 1 {
                        "Older 100%_match"
                    } else {
                        "Recent"
                    }
                ],
            )
            .unwrap();
        }
        let first = search_history(&conn, 60, "", None).unwrap();
        let cursor = HistoryCursor {
            visited_at: first[59].visited_at,
            id: first[59].id,
        };
        let next = search_history(&conn, 60, "", Some(&cursor)).unwrap();
        assert_eq!(next[0].id, 240);
        assert_eq!(
            search_history(&conn, 60, "100%_match", None).unwrap()[0].id,
            1
        );
        assert_eq!(
            search_history(&conn, usize::MAX, "", None).unwrap().len(),
            200
        );
        let plan: String = conn.query_row("EXPLAIN QUERY PLAN SELECT * FROM history ORDER BY visited_at DESC, id DESC LIMIT 60", [], |row| row.get(3)).unwrap();
        assert!(plan.contains("idx_history_recent"));
        assert!(!plan.contains("TEMP B-TREE"));
    }

    #[test]
    fn deep_page_seeks_into_the_chronological_index() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT,url TEXT,visited_at INTEGER);
            CREATE INDEX idx_history_recent ON history(visited_at DESC,id DESC);
            WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<100000)
            INSERT INTO history SELECT i,'page','https://example.test/',i FROM seq;",
        )
        .unwrap();
        let plan: String = conn
            .query_row(
                &format!("EXPLAIN QUERY PLAN {HISTORY_NEXT}"),
                params![61, "%%", 1000, 1000],
                |row| row.get(3),
            )
            .unwrap();
        assert!(
            plan.contains("SEARCH history USING INDEX idx_history_recent"),
            "{plan}"
        );
        let rows = search_history(
            &conn,
            61,
            "",
            Some(&HistoryCursor {
                visited_at: 1000,
                id: 1000,
            }),
        )
        .unwrap();
        assert_eq!(
            rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            (939..=999).rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn retention_prunes_only_history_older_than_the_selected_period() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER);").unwrap();
        conn.execute(
            "INSERT INTO history VALUES (1, 'old', 'https://old.test', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO history VALUES (2, 'recent', 'https://recent.test', 100)",
            [],
        )
        .unwrap();
        let now = 30 * 24 * 60 * 60 + 100;
        prune_expired(&conn, HistoryRetention::OneMonth, now).unwrap();
        let remaining: i64 = conn
            .query_row("SELECT count(*) FROM history", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 1);
        prune_expired(&conn, HistoryRetention::Always, now).unwrap();
        let retained: i64 = conn
            .query_row("SELECT count(*) FROM history", [], |row| row.get(0))
            .unwrap();
        assert_eq!(retained, 1);
    }

    #[test]
    fn clearing_history_does_not_touch_other_profile_data() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE history (id INTEGER PRIMARY KEY, title TEXT, url TEXT, visited_at INTEGER);
             CREATE TABLE site_data (id INTEGER PRIMARY KEY, value TEXT);
             INSERT INTO history VALUES (1, 'visited', 'https://example.test', 100);
             INSERT INTO site_data VALUES (1, 'keep');",
        )
        .unwrap();

        clear_all_history(&conn).unwrap();

        let history_count: i64 = conn
            .query_row("SELECT count(*) FROM history", [], |row| row.get(0))
            .unwrap();
        let site_data: String = conn
            .query_row("SELECT value FROM site_data WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(history_count, 0);
        assert_eq!(site_data, "keep");
    }

    #[test]
    fn clearing_history_data_rolls_back_together_on_failure() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,title TEXT,url TEXT,visited_at INTEGER); CREATE TABLE site_icons(site_key TEXT PRIMARY KEY); CREATE TABLE closed_tabs(id INTEGER PRIMARY KEY); INSERT INTO history VALUES(1,'Page','https://example.test/',1); INSERT INTO site_icons VALUES('example.test'); INSERT INTO closed_tabs VALUES(1); CREATE TRIGGER fail_icon_delete BEFORE DELETE ON site_icons BEGIN SELECT RAISE(ABORT,'fixture failure'); END;").unwrap();
        {
            let tx = conn.unchecked_transaction().unwrap();
            assert!(clear_history_data(&tx).is_err());
        }
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM history", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM site_icons", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        conn.execute_batch("DROP TRIGGER fail_icon_delete").unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        clear_history_data(&tx).unwrap();
        tx.commit().unwrap();
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM history", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM site_icons", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM closed_tabs", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
