use crate::backup::model::*;
use rusqlite::{params, Connection, OptionalExtension};

pub fn migrate(conn: &Connection) -> Result<(), String> {
    super::migrations::apply(conn, "backup-preference-outbox-v1", |conn| {
        conn.execute_batch(
        "CREATE TABLE backup_preference_tasks(id TEXT PRIMARY KEY, preferences TEXT NOT NULL, error TEXT);"
    ).map_err(|e|e.to_string())
    })
}
pub fn collect(conn: &Connection) -> Result<BackupData, String> {
    let notes = conn
        .prepare("SELECT url,title,text,updated_at FROM page_notes ORDER BY url")
        .map_err(|e| e.to_string())?
        .query_map([], |r| {
            Ok(super::notes_repo::PageNote {
                url: r.get(0)?,
                title: r.get(1)?,
                text: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut split_layouts: Vec<_> = super::split_repo::load(conn)?.into_values().collect();
    let tabs = super::session_repo::load_session_tabs(conn)?;
    for layout in &mut split_layouts {
        layout.normalize(&tabs);
    }
    split_layouts.sort_by(|a, b| a.workspace_id.cmp(&b.workspace_id));
    let site_protections =
        super::preferences_repo::load(conn, super::preferences_repo::SITE_PROTECTIONS_KEY)
            .ok()
            .flatten()
            .and_then(|raw| {
                serde_json::from_str::<crate::privacy::site_protections::SiteProtections>(&raw).ok()
            })
            .map(|p| p.sites)
            .unwrap_or_default();
    let cutoff = super::history_repo::current_unix_timestamp().saturating_sub(90 * 86_400);
    let history = match conn.prepare(
        "SELECT title, url, visited_at FROM history
         WHERE visited_at >= ?1
         ORDER BY visited_at DESC, id DESC
         LIMIT 5000",
    ) {
        Ok(mut stmt) => stmt
            .query_map([cutoff], |r| {
                Ok(BackupHistoryEntry {
                    title: r.get(0)?,
                    url: r.get(1)?,
                    visited_at: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|entry| crate::backup::validation::page_url(&entry.url).is_ok())
            .collect(),
        Err(_) => Vec::new(),
    };
    let extensions = super::extensions_repo::get_all(conn)
        .unwrap_or_default()
        .into_iter()
        .map(|rec| {
            // Only extensions installed from the store can be installed again from it.
            let source = match rec.store_id {
                Some(store_id) => ExtensionBackupSource::Store { store_id },
                None => ExtensionBackupSource::Unpacked,
            };
            BackupExtension {
                id: rec.id,
                name: rec.name,
                version: rec.version,
                enabled: rec.enabled,
                source,
            }
        })
        .collect();
    let vault = {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let has_vault_table = conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='vault_meta'",
                [],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        let meta = if has_vault_table {
            conn.query_row(
                "SELECT header, auto_lock_minutes, require_hello FROM vault_meta WHERE id=1",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, i64>(2)? != 0,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?
        } else {
            None
        };
        match meta {
            Some((header, auto_lock_minutes, require_hello)) => {
                let entries = super::vault_repo::rows(conn)?
                    .into_iter()
                    .map(|row| BackupVaultEntry {
                        id: row.id,
                        blob: STANDARD.encode(&row.blob),
                        updated_at: row.updated_at,
                    })
                    .collect();
                let mut records = Vec::new();
                for kind in ["card", "contact"] {
                    for row in super::vault_repo::records(conn, kind)? {
                        records.push(BackupVaultRecord {
                            id: row.id,
                            kind: row.kind,
                            blob: STANDARD.encode(&row.blob),
                            updated_at: row.updated_at,
                        });
                    }
                }
                Some(BackupVault {
                    header,
                    auto_lock_minutes,
                    require_hello,
                    entries,
                    records,
                })
            }
            None => None,
        }
    };
    Ok(BackupData {
        bookmarks: super::bookmarks_repo::get_bookmark_data(conn)?,
        workspaces: super::workspace_repo::list_workspaces(conn)?,
        sessions: super::saved_sessions_repo::list(conn)?,
        notes,
        site_search: super::site_search_repo::list(conn)?,
        tabs: backup_tabs(&tabs),
        split_layouts,
        site_protections,
        history,
        extensions,
        vault,
    })
}
pub fn pending(conn: &Connection) -> Result<Option<PreferenceTask>, String> {
    let row: Option<(String, String, Option<String>)> = conn
        .query_row(
            "SELECT id,preferences,error FROM backup_preference_tasks ORDER BY rowid LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    row.map(|(id, json, error)| {
        Ok(PreferenceTask {
            id,
            preferences: serde_json::from_str(&json).map_err(|e| e.to_string())?,
            error,
        })
    })
    .transpose()
}
pub fn acknowledge(conn: &Connection, id: &str, error: Option<&str>) -> Result<(), String> {
    let changed = if let Some(error) = error {
        conn.execute(
            "UPDATE backup_preference_tasks SET error=?2 WHERE id=?1",
            params![id, error],
        )
    } else {
        conn.execute("DELETE FROM backup_preference_tasks WHERE id=?1", [id])
    }
    .map_err(|e| e.to_string())?;
    if changed != 1 {
        return Err("backup.preference_task_missing".into());
    }
    Ok(())
}

/// Data and the optional preference task commit together. The caller still owns the browser operation lock.
pub fn commit(
    conn: &Connection,
    current: &BackupData,
    merged: &BackupData,
    task: Option<&PreferenceTask>,
) -> Result<(), String> {
    commit_with(conn, current, merged, task, &[])
}
/// `replaced` groups are wiped inside the transaction, so `merged` holds their complete new content.
pub fn commit_with(
    conn: &Connection,
    current: &BackupData,
    merged: &BackupData,
    task: Option<&PreferenceTask>,
    replaced: &[RestoreGroup],
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    // A wiped group has no surviving rows, so every merged row of it is inserted.
    let kept = |group| !replaced.contains(&group);
    let wipe = |sql: &str| tx.execute_batch(sql).map_err(|e| e.to_string());
    if !kept(RestoreGroup::Bookmarks) {
        wipe("DELETE FROM bookmarks; DELETE FROM bookmark_folders;")?;
    }
    if !kept(RestoreGroup::Notes) {
        wipe("DELETE FROM page_notes;")?;
    }
    if !kept(RestoreGroup::SiteSearch) {
        wipe("DELETE FROM site_search_shortcuts;")?;
    }
    if !kept(RestoreGroup::Sessions) {
        wipe("DELETE FROM saved_session_pages; DELETE FROM saved_sessions;")?;
    }
    if !kept(RestoreGroup::History) {
        wipe("DELETE FROM history;")?;
    }
    if !kept(RestoreGroup::Vault) && merged.vault.is_some() {
        super::vault_repo::migrate(&tx)?;
        wipe("DELETE FROM vault_entries; DELETE FROM vault_records; DELETE FROM vault_meta;")?;
    }
    let workspace_ids: std::collections::HashSet<_> =
        current.workspaces.iter().map(|v| v.id.as_str()).collect();
    let folder_ids: std::collections::HashSet<_> = current
        .bookmarks
        .folders
        .iter()
        .filter(|_| kept(RestoreGroup::Bookmarks))
        .map(|v| v.id)
        .collect();
    let bookmark_ids: std::collections::HashSet<_> = current
        .bookmarks
        .bookmarks
        .iter()
        .filter(|_| kept(RestoreGroup::Bookmarks))
        .map(|v| v.id)
        .collect();
    let note_urls: std::collections::HashSet<_> = current
        .notes
        .iter()
        .filter(|_| kept(RestoreGroup::Notes))
        .map(|v| v.url.as_str())
        .collect();
    let keywords: std::collections::HashSet<_> = current
        .site_search
        .iter()
        .filter(|_| kept(RestoreGroup::SiteSearch))
        .map(|v| v.keyword.to_lowercase())
        .collect();
    let session_ids: std::collections::HashSet<_> = current
        .sessions
        .iter()
        .filter(|_| kept(RestoreGroup::Sessions))
        .map(|v| v.id)
        .collect();
    for ws in &merged.workspaces {
        if !workspace_ids.contains(ws.id.as_str()) {
            super::workspace_repo::create_workspace(&tx, ws)?;
        }
    }
    for folder in &merged.bookmarks.folders {
        if !folder_ids.contains(&folder.id) {
            tx.execute(
                "INSERT INTO bookmark_folders(id,name,created_at) VALUES(?1,?2,unixepoch())",
                params![folder.id, folder.name],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    for item in &merged.bookmarks.bookmarks {
        if !bookmark_ids.contains(&item.id) {
            tx.execute("INSERT INTO bookmarks(id,title,url,icon,folder_id,created_at) VALUES(?1,?2,?3,?4,?5,unixepoch())",params![item.id,item.title,item.url,item.icon,item.folder_id]).map_err(|e|e.to_string())?;
        }
    }
    for note in &merged.notes {
        if !note_urls.contains(note.url.as_str()) {
            tx.execute(
                "INSERT INTO page_notes VALUES(?1,?2,?3,?4)",
                params![note.url, note.title, note.text, note.updated_at],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    for search in &merged.site_search {
        if !keywords.contains(&search.keyword.to_lowercase()) {
            tx.execute(
                "INSERT INTO site_search_shortcuts VALUES(?1,?2,?3)",
                params![search.keyword, search.name, search.template],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    for session in &merged.sessions {
        if !session_ids.contains(&session.id) {
            tx.execute(
                "INSERT INTO saved_sessions VALUES(?1,?2)",
                params![session.id, session.name],
            )
            .map_err(|e| e.to_string())?;
            for (position, page) in session.pages.iter().enumerate() {
                tx.execute(
                    "INSERT INTO saved_session_pages VALUES(?1,?2,?3,?4,?5,?6)",
                    params![
                        session.id,
                        position as i64,
                        page.title,
                        page.url,
                        page.is_pinned,
                        page.is_selected
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    // Backup documents intentionally omit identities. Existing local tabs must
    // keep theirs in this same transaction, including after an immediate crash.
    let local: std::collections::HashMap<_, _> = super::session_repo::load_session_tabs(&tx)?
        .into_iter()
        .map(|tab| (tab.id.clone(), tab))
        .collect();
    let tabs: Vec<_> = merged
        .tabs
        .iter()
        .map(|row| {
            let mut tab = row.tab();
            if let Some(existing) = local.get(&row.id) {
                tab.container_id = existing.container_id.clone();
            }
            tab
        })
        .collect();
    super::session_repo::save_session_tabs(&tx, &tabs)?;
    super::split_repo::save(
        &tx,
        &merged
            .split_layouts
            .iter()
            .cloned()
            .map(|l| (l.workspace_id.clone(), l))
            .collect(),
    )?;
    if !kept(RestoreGroup::Privacy) || merged.site_protections != current.site_protections {
        let encoded = serde_json::to_string(&crate::privacy::site_protections::SiteProtections {
            sites: merged.site_protections.clone(),
        })
        .map_err(|e| e.to_string())?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS app_preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .map_err(|e| e.to_string())?;
        super::preferences_repo::store(
            &tx,
            super::preferences_repo::SITE_PROTECTIONS_KEY,
            &encoded,
        )?;
    }
    let existing_history: std::collections::HashSet<(String, i64)> = current
        .history
        .iter()
        .filter(|_| kept(RestoreGroup::History))
        .map(|entry| (entry.url.clone(), entry.visited_at))
        .collect();
    for entry in &merged.history {
        if !existing_history.contains(&(entry.url.clone(), entry.visited_at)) {
            tx.execute(
                "INSERT INTO history(title, url, visited_at) VALUES(?1, ?2, ?3)",
                params![entry.title, entry.url, entry.visited_at],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if (!kept(RestoreGroup::Vault) || merged.vault != current.vault) && merged.vault.is_some() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        super::vault_repo::migrate(&tx)?;
        if let Some(vault) = &merged.vault {
            let has_hello = serde_json::from_str::<crate::vault::crypto::Header>(&vault.header)
                .map(|h| h.hello.is_some())
                .unwrap_or(false);
            let require_hello = i64::from(vault.require_hello && has_hello);
            tx.execute(
                "INSERT INTO vault_meta(id, header, auto_lock_minutes, require_hello) VALUES(1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET header=excluded.header, auto_lock_minutes=excluded.auto_lock_minutes, require_hello=excluded.require_hello",
                params![vault.header, vault.auto_lock_minutes, require_hello],
            )
            .map_err(|e| e.to_string())?;
            for entry in &vault.entries {
                let blob = STANDARD
                    .decode(&entry.blob)
                    .map_err(|_| "backup.invalid_document".to_string())?;
                super::vault_repo::put(&tx, &entry.id, &blob, entry.updated_at)?;
            }
            for rec in &vault.records {
                let blob = STANDARD
                    .decode(&rec.blob)
                    .map_err(|_| "backup.invalid_document".to_string())?;
                super::vault_repo::put_record(&tx, &rec.id, &rec.kind, &blob, rec.updated_at)?;
            }
        }
    }
    if let Some(task) = task {
        tx.execute(
            "INSERT INTO backup_preference_tasks(id,preferences) VALUES(?1,?2)",
            params![
                task.id,
                serde_json::to_string(&task.preferences).map_err(|e| e.to_string())?
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Converts persisted tabs into backup tabs with at most one active tab.
/// Multi-window sessions persist one active tab per window, while backup snapshots represent a
/// single selection (preferring the active tab of the main window).
fn backup_tabs(tabs: &[crate::state::tab_model::TabInfo]) -> Vec<BackupTab> {
    let active_index = tabs
        .iter()
        .position(|tab| tab.is_active && tab.window_id == crate::state::tab_model::MAIN_WINDOW_ID)
        .or_else(|| tabs.iter().position(|tab| tab.is_active));
    tabs.iter()
        .enumerate()
        .map(|(index, tab)| {
            let mut backup_tab = BackupTab::from(tab);
            backup_tab.is_active = active_index == Some(index);
            backup_tab
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::backup_tabs;
    use crate::state::tab_model::{TabInfo, MAIN_WINDOW_ID};

    #[test]
    fn backup_tabs_keeps_only_main_window_active_tab_across_windows() {
        let mut second_window_tab = TabInfo::new(
            "tab-2".into(),
            "https://two.test".into(),
            "ws-default".into(),
            true,
        );
        second_window_tab.window_id = "window-2".into();

        let main_window_tab = TabInfo::new(
            "tab-1".into(),
            "https://one.test".into(),
            "ws-default".into(),
            true,
        );
        assert_eq!(main_window_tab.window_id, MAIN_WINDOW_ID);

        let inactive_tab = TabInfo::new(
            "tab-3".into(),
            "https://three.test".into(),
            "ws-default".into(),
            false,
        );

        let result = backup_tabs(&[second_window_tab, main_window_tab, inactive_tab]);
        assert_eq!(result.iter().filter(|tab| tab.is_active).count(), 1);
        assert!(!result[0].is_active);
        assert!(result[1].is_active);
        assert!(!result[2].is_active);
    }

    #[test]
    fn backup_tabs_falls_back_to_first_active_tab_when_main_has_none() {
        let mut w2_tab = TabInfo::new(
            "tab-2".into(),
            "https://two.test".into(),
            "ws-default".into(),
            true,
        );
        w2_tab.window_id = "window-2".into();
        let mut w3_tab = TabInfo::new(
            "tab-3".into(),
            "https://three.test".into(),
            "ws-default".into(),
            true,
        );
        w3_tab.window_id = "window-3".into();

        let result = backup_tabs(&[w2_tab, w3_tab]);
        assert_eq!(result.iter().filter(|tab| tab.is_active).count(), 1);
        assert!(result[0].is_active);
        assert!(!result[1].is_active);
    }
}
