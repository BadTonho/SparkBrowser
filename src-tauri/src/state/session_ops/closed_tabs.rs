use crate::{
    database::closed_tabs_repo::{self, ClosedTab},
    state::{
        browser_state::{BrowserState, TabSnapshot},
        tab_checkpoint::TabCheckpoint,
        tab_model::TabInfo,
    },
    window::webview_manager::sync_all_webviews,
};
use serde::Serialize;
use tauri::{AppHandle, State};

fn now() -> i64 {
    TabInfo::current_epoch_secs() as i64
}
fn next_id(state: &BrowserState) -> Result<String, String> {
    let mut counter = state
        .session()
        .edit_next_tab_counter()
        .lock()
        .map_err(|e| e.to_string())?;
    let id = format!("tab-{}", *counter);
    *counter = counter.checked_add(1).ok_or("closed_tabs.id_limit")?;
    Ok(id)
}
pub fn notify(app: &AppHandle, state: &BrowserState) {
    crate::taskbar::refresh(app);
    let rows = state.infrastructure().db().lock().ok().and_then(|db| {
        db.as_ref()
            .and_then(|conn| closed_tabs_repo::list(conn, now()).ok())
    });
    if let Some(rows) = rows {
        crate::error_log::ignored(crate::security::emit_shell(
            app,
            "closed-tabs-updated",
            rows,
        ));
    }
}
pub(super) fn publish(app: &AppHandle, state: &BrowserState, window_id: &str) -> TabSnapshot {
    if let Err(error) = sync_all_webviews(app, state) {
        crate::error_log::ignored(crate::security::emit_shell(
            app,
            "browser-error",
            format!("The session was saved, but a page could not be displayed: {error}"),
        ));
    }
    let snapshot = crate::state::publish::publish_tabs(app, state, window_id);
    crate::security::emit_shell_all(app, "privacy-stats-updated", state.snapshot_privacy_stats());
    notify(app, state);
    snapshot
}
/// Called with tab_operations held. Reconciliation occurs only after the transaction commits.
pub(super) fn close_one(
    app: &AppHandle,
    state: &BrowserState,
    id: &str,
    _engine: Option<&str>,
) -> Result<TabSnapshot, String> {
    state.refresh_visible_tabs()?;
    let before = TabCheckpoint::capture(state)?;
    let window_id = before
        .tabs
        .iter()
        .find(|tab| tab.id == id)
        .map(|tab| tab.window_id.clone())
        .ok_or("closed_tabs.not_found")?;
    // What the window showing this tab had selected, so closing it picks that window's next tab.
    let active_tab = before
        .active_tab_of(&window_id)
        .unwrap_or_default()
        .to_string();
    let active_workspace = before
        .active_workspace_of(&window_id)
        .unwrap_or(crate::state::workspace_model::DEFAULT_WORKSPACE_ID)
        .to_string();
    let workspaces = state
        .session()
        .edit_workspaces()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let closed_ids = [id.to_owned()];
    let rows = closed_tabs_repo::records(&before.tabs, &closed_ids, &workspaces, now());
    let mut remaining_layouts = before.layouts.clone();
    remaining_layouts.retain(|_, layout| layout.remove_member(id));
    let partner = remaining_layouts
        .get(&active_workspace)
        .filter(|_| active_tab == id)
        .map(|layout| layout.focused_tab_id.clone())
        .or_else(|| {
            before
                .layouts
                .get(&active_workspace)
                .filter(|layout| layout.contains(id))
                .map(|layout| {
                    if layout.left_tab_id == id {
                        layout.right_tab_id.clone()
                    } else {
                        layout.left_tab_id.clone()
                    }
                })
        });
    let result = (|| {
        state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|tab| tab.id != id);
        *state
            .session()
            .edit_split_layouts()
            .lock()
            .map_err(|e| e.to_string())? = remaining_layouts;
        if active_tab == id {
            let target = {
                let tabs = state
                    .session()
                    .edit_tabs()
                    .lock()
                    .map_err(|e| e.to_string())?;
                partner.or_else(|| {
                    tabs.iter()
                        .rev()
                        .find(|tab| {
                            tab.window_id == window_id && tab.workspace_id == active_workspace
                        })
                        .map(|tab| tab.id.clone())
                })
            };
            let target = if let Some(target) = target {
                target
            } else {
                let target = next_id(state)?;
                state
                    .session()
                    .edit_tabs()
                    .lock()
                    .map_err(|e| e.to_string())?
                    .push({
                        let mut tab = TabInfo::new(
                            target.clone(),
                            crate::window::new_tab::URL.into(),
                            active_workspace.clone(),
                            false,
                        );
                        tab.window_id = window_id.clone();
                        tab
                    });
                target
            };
            state.select_tab(&target)?;
        }
        state.persist_tab_closure(&rows, &before.tabs, &closed_ids)
    })();
    if let Err(error) = result {
        before.restore(state)?;
        return Err(error);
    }
    crate::commands::tab_dividers::notify(app);
    if before
        .tabs
        .iter()
        .any(|tab| tab.id == id && tab.is_ephemeral)
    {
        if let Err(error) = crate::window::webview_manager::close_tab_webview(app, id) {
            crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
        } else {
            crate::window::ephemeral::purge_ephemeral_tab_data(app, id);
        }
    }
    Ok(publish(app, state, &window_id))
}

#[tauri::command]
pub async fn get_closed_tabs(state: State<'_, BrowserState>) -> Result<Vec<ClosedTab>, String> {
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    closed_tabs_repo::list(
        db.as_ref().ok_or("closed_tabs.database_unavailable")?,
        now(),
    )
}
#[tauri::command]
pub async fn clear_closed_tabs(
    app: AppHandle,
    state: State<'_, BrowserState>,
) -> Result<(), String> {
    let _operation = state.session().operation().await;
    {
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        closed_tabs_repo::clear(db.as_ref().ok_or("closed_tabs.database_unavailable")?)?;
    }
    notify(&app, &state);
    Ok(())
}
#[derive(Serialize)]
pub struct ReopenClosedTabResult {
    pub snapshot: TabSnapshot,
    pub workspace_missing: bool,
}

pub fn insertion_index(tabs: &[TabInfo], workspace: &str, position: usize) -> usize {
    let positions: Vec<_> = tabs
        .iter()
        .enumerate()
        .filter(|(_, tab)| tab.workspace_id == workspace)
        .map(|(index, _)| index)
        .collect();
    positions
        .get(position)
        .copied()
        .or_else(|| positions.last().map(|index| index + 1))
        .unwrap_or(tabs.len())
}
#[tauri::command]
pub async fn reopen_closed_tab(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    id: Option<i64>,
) -> Result<Option<ReopenClosedTabResult>, String> {
    let _operation = state.session().operation().await;
    let row = {
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let rows = closed_tabs_repo::list(
            db.as_ref().ok_or("closed_tabs.database_unavailable")?,
            now(),
        )?;
        if let Some(id) = id {
            Some(
                rows.into_iter()
                    .find(|row| row.id == id)
                    .ok_or("closed_tabs.not_found")?,
            )
        } else {
            rows.into_iter().next()
        }
    };
    let Some(row) = row else {
        return Ok(None);
    };
    if crate::privacy::adblock_engine::site_is_protected(&state, &row.url)
        && crate::privacy::adblock_engine::should_block_url(
            &row.url,
            *state
                .policies()
                .shield_enabled()
                .lock()
                .map_err(|e| e.to_string())?,
        )
    {
        return Err("closed_tabs.blocked".into());
    }
    if !crate::window::new_tab::valid_tab_url(&row.url) {
        return Err("closed_tabs.invalid_url".into());
    }
    let window_id = crate::commands::access::caller_window(&webview);
    let before = TabCheckpoint::capture(&state)?;
    let workspace_missing = !state
        .session()
        .edit_workspaces()
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|ws| ws.id == row.workspace_id);
    let workspace = if workspace_missing {
        before
            .active_workspace_of(&window_id)
            .unwrap_or(crate::state::workspace_model::DEFAULT_WORKSPACE_ID)
            .to_string()
    } else {
        row.workspace_id.clone()
    };
    let id = loop {
        let id = format!(
            "reopened-{}",
            crate::window::webview_manager::create_internal_bridge_token()
        );
        if !before.tabs.iter().any(|tab| tab.id == id) {
            break id;
        }
    };
    let mut tab = TabInfo::new(id.clone(), row.url, workspace.clone(), false);
    tab.title = row.title;
    tab.is_pinned = row.is_pinned;
    tab.window_id.clone_from(&window_id);
    let result = (|| {
        let mut tabs = state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?;
        let index = insertion_index(&tabs, &workspace, row.position);
        tabs.insert(index, tab);
        drop(tabs);
        state.select_tab(&id)?;
        state.persist_tab_change(&[], Some(row.id))
    })();
    if let Err(error) = result {
        before.restore(&state)?;
        return Err(error);
    }
    Ok(Some(ReopenClosedTabResult {
        snapshot: publish(&app, &state, &window_id),
        workspace_missing,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_and_reopening_are_atomic_with_session_persistence() {
        let state = BrowserState::default();
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::database::connection::initialize_schema(&conn).unwrap();
        *state.infrastructure().db().lock().unwrap() = Some(conn);
        state.persist_session().unwrap();
        let original = state.snapshot_tabs();
        let records = closed_tabs_repo::records(&original, &[original[0].id.clone()], &[], now());
        state.infrastructure().db().lock().unwrap().as_ref().unwrap().execute_batch("CREATE TRIGGER fail_close BEFORE INSERT ON closed_tabs BEGIN SELECT RAISE(ABORT, 'Artificial failure'); END;").unwrap();
        state.session().edit_tabs().lock().unwrap().clear();
        assert!(state.persist_tab_change(&records, None).is_err());
        let db = state.infrastructure().db().lock().unwrap();
        let conn = db.as_ref().unwrap();
        assert_eq!(
            crate::database::session_repo::load_session_tabs(conn)
                .unwrap()
                .len(),
            1
        );
        assert!(closed_tabs_repo::list(conn, now()).unwrap().is_empty());
        conn.execute_batch("DROP TRIGGER fail_close").unwrap();
        drop(db);
        state.persist_tab_change(&records, None).unwrap();
        let row = closed_tabs_repo::list(
            state
                .infrastructure()
                .db()
                .lock()
                .unwrap()
                .as_ref()
                .unwrap(),
            now(),
        )
        .unwrap()
        .remove(0);
        *state.session().edit_tabs().lock().unwrap() = original;
        state.infrastructure().db().lock().unwrap().as_ref().unwrap().execute_batch("CREATE TRIGGER fail_reopen BEFORE INSERT ON session_tabs BEGIN SELECT RAISE(ABORT, 'Artificial failure'); END;").unwrap();
        assert!(state.persist_tab_change(&[], Some(row.id)).is_err());
        assert_eq!(
            closed_tabs_repo::list(
                state
                    .infrastructure()
                    .db()
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap(),
                now()
            )
            .unwrap()
            .len(),
            1
        );
    }
    #[test]
    fn reopening_uses_available_positions_inside_the_target_workspace() {
        let tabs = vec![
            TabInfo::new("1".into(), "https://example.test".into(), "a".into(), true),
            TabInfo::new("2".into(), "https://example.test".into(), "b".into(), false),
            TabInfo::new("3".into(), "https://example.test".into(), "a".into(), false),
        ];
        assert_eq!(insertion_index(&tabs, "a", 1), 2);
        assert_eq!(insertion_index(&tabs, "b", 99), 2);
        assert_eq!(insertion_index(&tabs, "missing", 0), 3);
    }
}
