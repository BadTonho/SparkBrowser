//! Opening and closing browser windows in the session state.
use crate::{
    database::closed_tabs_repo,
    state::{
        browser_state::BrowserState,
        tab_checkpoint::TabCheckpoint,
        tab_model::{TabInfo, MAIN_WINDOW_ID},
    },
};

const WINDOW_PREFIX: &str = "window-";

/// The first unused `window-<n>` id (the first window is always `main`).
pub fn next_window_id(state: &BrowserState) -> String {
    let open = state.session().window_ids();
    (2u32..)
        .map(|n| format!("{WINDOW_PREFIX}{n}"))
        .find(|id| !open.contains(id))
        .expect("an unused window id")
}

/// Registers a window with one new-tab page in `workspace_id`, committed to the session like any tab
/// change. Returns the tab the window starts with.
pub fn open_window(
    state: &BrowserState,
    window_id: &str,
    workspace_id: &str,
) -> Result<String, String> {
    if state.session().window(window_id).is_some() {
        return Err("windows.already_open".into());
    }
    let tab_id = {
        let mut counter = state
            .session()
            .edit_next_tab_counter()
            .lock()
            .map_err(|e| e.to_string())?;
        let id = format!("tab-{}", *counter);
        *counter += 1;
        id
    };
    TabCheckpoint::commit_with_activation(state, Some((&tab_id, true)), || {
        state
            .session()
            .open_window(window_id, tab_id.clone(), workspace_id.to_string())?;
        let mut tab = TabInfo::new(
            tab_id.clone(),
            crate::state::browser_state::DEFAULT_HOME_URL.to_string(),
            workspace_id.to_string(),
            true,
        );
        tab.window_id = window_id.to_string();
        state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .push(tab);
        state.select_tab(&tab_id)?;
        Ok(())
    })?;
    Ok(tab_id)
}

/// Moves a tab to another window and selects it there. Returns the window it came from. The window
/// it leaves selects a neighbour (or a new-tab page when that was its last tab).
pub fn move_tab(state: &BrowserState, tab_id: &str, target: &str) -> Result<String, String> {
    if state.session().window(target).is_none() {
        return Err("windows.not_found".into());
    }
    move_tab_into(state, tab_id, target, false)
}

/// Moves a tab into a window that does not exist yet, so the new window starts with only that tab
/// (no extra new-tab page). Returns the window the tab came from.
pub fn move_tab_to_new_window(
    state: &BrowserState,
    tab_id: &str,
    new_window_id: &str,
) -> Result<String, String> {
    if state.session().window(new_window_id).is_some() {
        return Err("windows.already_open".into());
    }
    move_tab_into(state, tab_id, new_window_id, true)
}

fn move_tab_into(
    state: &BrowserState,
    tab_id: &str,
    target: &str,
    create_target: bool,
) -> Result<String, String> {
    let source = state.window_of_tab(tab_id)?;
    if source == target {
        return Ok(source);
    }
    TabCheckpoint::commit_with_activation(state, Some((tab_id, false)), || {
        if create_target {
            let workspace = state
                .snapshot_tabs()
                .into_iter()
                .find(|tab| tab.id == tab_id)
                .map(|tab| tab.workspace_id)
                .ok_or("Tab was not found")?;
            state
                .session()
                .open_window(target, tab_id.to_string(), workspace)?;
        }
        let source_state = state.session().window(&source).ok_or("windows.not_found")?;
        let was_active = source_state
            .edit_active_tab_id()
            .lock()
            .map_err(|e| e.to_string())?
            .as_str()
            == tab_id;
        let source_workspace = source_state
            .edit_active_workspace_id()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        state
            .session()
            .edit_split_layouts()
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|_, layout| layout.remove_member(tab_id));
        if was_active {
            let replacement = {
                let tabs = state
                    .session()
                    .edit_tabs()
                    .lock()
                    .map_err(|e| e.to_string())?;
                let others = || {
                    tabs.iter()
                        .rev()
                        .filter(|t| t.window_id == source && t.id != tab_id)
                };
                others()
                    .find(|t| t.workspace_id == source_workspace)
                    .or_else(|| others().next())
                    .map(|t| t.id.clone())
            };
            let replacement = match replacement {
                Some(id) => id,
                None => {
                    let id = {
                        let mut counter = state
                            .session()
                            .edit_next_tab_counter()
                            .lock()
                            .map_err(|e| e.to_string())?;
                        let id = format!("tab-{}", *counter);
                        *counter += 1;
                        id
                    };
                    let mut tab = TabInfo::new(
                        id.clone(),
                        crate::window::new_tab::URL.into(),
                        source_workspace.clone(),
                        false,
                    );
                    tab.window_id = source.clone();
                    state
                        .session()
                        .edit_tabs()
                        .lock()
                        .map_err(|e| e.to_string())?
                        .push(tab);
                    id
                }
            };
            state.select_tab(&replacement)?;
        }
        {
            let mut tabs = state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?;
            // It joins the end of the destination's tabs, like a tab opened there.
            let index = tabs
                .iter()
                .position(|t| t.id == tab_id)
                .ok_or("Tab was not found")?;
            let mut tab = tabs.remove(index);
            tab.window_id = target.to_string();
            tabs.push(tab);
        }
        state.select_tab(tab_id)?;
        Ok(())
    })?;
    Ok(source)
}

/// What closing a window removed, so the native pages can follow.
pub struct ClosedWindow {
    pub tab_ids: Vec<String>,
    pub ephemeral_tab_ids: Vec<String>,
}

/// Removes a window and moves its tabs to the recently closed list, where they can be reopened.
/// The main window cannot be closed this way: closing it ends the app.
pub fn close_window(state: &BrowserState, window_id: &str) -> Result<ClosedWindow, String> {
    if window_id == MAIN_WINDOW_ID {
        return Err("windows.cannot_close_main".into());
    }
    let before = TabCheckpoint::capture(state)?;
    let tab_ids: Vec<String> = before
        .tabs
        .iter()
        .filter(|tab| tab.window_id == window_id)
        .map(|tab| tab.id.clone())
        .collect();
    let ephemeral_tab_ids = before
        .tabs
        .iter()
        .filter(|tab| tab.window_id == window_id && tab.is_ephemeral)
        .map(|tab| tab.id.clone())
        .collect();
    let workspaces = state
        .session()
        .edit_workspaces()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let rows = closed_tabs_repo::records(
        &before.tabs,
        &tab_ids,
        &workspaces,
        TabInfo::current_epoch_secs() as i64,
    );
    let result = (|| {
        state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|tab| tab.window_id != window_id);
        state
            .session()
            .edit_split_layouts()
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|_, layout| tab_ids.iter().all(|id| layout.remove_member(id)));
        state.session().close_window(window_id)?;
        state.persist_tab_change(&rows, None)
    })();
    if let Err(error) = result {
        before.restore(state)?;
        return Err(error);
    }
    state.surfaces().forget_viewport(window_id);
    Ok(ClosedWindow {
        tab_ids,
        ephemeral_tab_ids,
    })
}

/// What happened when the main window was closed while `heir` stayed open.
pub struct MainTakeOver {
    /// The main window's own tabs, now in the recently closed list.
    pub closed: ClosedWindow,
    /// `heir`'s tabs, now in the main window; their pages must be rebuilt there.
    pub moved_tab_ids: Vec<String>,
}

/// Closes the main window while another window, `heir`, stays open. Much of the browser lives in the
/// main window, so it never goes away: it takes over `heir`'s tabs and selection, its own tabs move to
/// the recently closed list (as when any other window closes) and `heir` is removed.
pub fn main_takes_over(state: &BrowserState, heir: &str) -> Result<MainTakeOver, String> {
    if heir == MAIN_WINDOW_ID {
        return Err("windows.cannot_close_main".into());
    }
    let heir_state = state.session().window(heir).ok_or("windows.not_found")?;
    let main_state = state
        .session()
        .window(MAIN_WINDOW_ID)
        .ok_or("windows.not_found")?;
    let before = TabCheckpoint::capture(state)?;
    let in_window = |window: &str| -> Vec<String> {
        before
            .tabs
            .iter()
            .filter(|tab| tab.window_id == window)
            .map(|tab| tab.id.clone())
            .collect()
    };
    let tab_ids = in_window(MAIN_WINDOW_ID);
    let moved_tab_ids = in_window(heir);
    let ephemeral_tab_ids = before
        .tabs
        .iter()
        .filter(|tab| tab.window_id == MAIN_WINDOW_ID && tab.is_ephemeral)
        .map(|tab| tab.id.clone())
        .collect();
    let workspaces = state
        .session()
        .edit_workspaces()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let rows = closed_tabs_repo::records(
        &before.tabs,
        &tab_ids,
        &workspaces,
        TabInfo::current_epoch_secs() as i64,
    );
    let result = (|| {
        let active_tab = heir_state
            .edit_active_tab_id()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let active_workspace = heir_state
            .edit_active_workspace_id()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        {
            let mut tabs = state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?;
            tabs.retain(|tab| tab.window_id != MAIN_WINDOW_ID);
            for tab in tabs.iter_mut().filter(|tab| tab.window_id == heir) {
                tab.window_id = MAIN_WINDOW_ID.to_string();
            }
        }
        state
            .session()
            .edit_split_layouts()
            .lock()
            .map_err(|e| e.to_string())?
            .retain(|_, layout| tab_ids.iter().all(|id| layout.remove_member(id)));
        *main_state
            .edit_active_tab_id()
            .lock()
            .map_err(|e| e.to_string())? = active_tab;
        *main_state
            .edit_active_workspace_id()
            .lock()
            .map_err(|e| e.to_string())? = active_workspace;
        state.session().close_window(heir)?;
        state.persist_tab_change(&rows, None)
    })();
    if let Err(error) = result {
        before.restore(state)?;
        return Err(error);
    }
    state.surfaces().forget_viewport(heir);
    Ok(MainTakeOver {
        closed: ClosedWindow {
            tab_ids,
            ephemeral_tab_ids,
        },
        moved_tab_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::browser_state::INITIAL_TAB_ID;

    fn state_with_database() -> BrowserState {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::database::connection::initialize_schema(&conn).unwrap();
        let state = BrowserState::default();
        crate::recovery::startup::restore(&state, conn).unwrap();
        state
    }

    #[test]
    fn a_new_window_starts_with_its_own_tab_and_leaves_main_alone() {
        let state = state_with_database();
        assert_eq!(next_window_id(&state), "window-2");
        let tab = open_window(&state, "window-2", "ws-personal").unwrap();
        assert_eq!(next_window_id(&state), "window-3");
        assert_eq!(state.window_of_tab(&tab).unwrap(), "window-2");
        assert_eq!(
            *state.session().edit_active_tab_id().lock().unwrap(),
            INITIAL_TAB_ID
        );
        let second = state.snapshot_packet_for("window-2");
        assert_eq!(second.tabs.len(), 1);
        assert!(second.tabs[0].is_active);
        assert_eq!(state.snapshot_packet().tabs.len(), 1);
        assert!(open_window(&state, "window-2", "ws-personal").is_err());
    }

    #[test]
    fn closing_a_window_keeps_its_tabs_in_the_recently_closed_list() {
        let state = state_with_database();
        let tab = open_window(&state, "window-2", "ws-personal").unwrap();
        let closed = close_window(&state, "window-2").unwrap();
        assert_eq!(closed.tab_ids, vec![tab]);
        assert!(state.session().window("window-2").is_none());
        assert_eq!(state.snapshot_tabs().len(), 1);
        let rows = closed_tabs_repo::list(
            state
                .infrastructure()
                .db()
                .lock()
                .unwrap()
                .as_ref()
                .unwrap(),
            TabInfo::current_epoch_secs() as i64,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(close_window(&state, MAIN_WINDOW_ID).is_err());
    }

    #[test]
    fn closing_main_hands_it_the_other_window_and_keeps_its_own_tabs_as_closed() {
        let state = state_with_database();
        let kept = open_window(&state, "window-2", "ws-personal").unwrap();
        let taken = main_takes_over(&state, "window-2").unwrap();
        assert_eq!(taken.closed.tab_ids, vec![INITIAL_TAB_ID.to_string()]);
        assert_eq!(taken.moved_tab_ids, vec![kept.clone()]);
        assert!(state.session().window("window-2").is_none());
        assert_eq!(state.session().window_ids(), vec![MAIN_WINDOW_ID]);
        assert_eq!(state.window_of_tab(&kept).unwrap(), MAIN_WINDOW_ID);
        assert_eq!(*state.session().edit_active_tab_id().lock().unwrap(), kept);
        let main = state.snapshot_packet_for(MAIN_WINDOW_ID);
        assert_eq!(main.tabs.len(), 1);
        assert!(main.tabs[0].is_active);
        let rows = closed_tabs_repo::list(
            state
                .infrastructure()
                .db()
                .lock()
                .unwrap()
                .as_ref()
                .unwrap(),
            TabInfo::current_epoch_secs() as i64,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(main_takes_over(&state, MAIN_WINDOW_ID).is_err());
        assert!(main_takes_over(&state, "window-9").is_err());
    }

    #[test]
    fn a_failed_take_over_leaves_both_windows_as_they_were() {
        let state = state_with_database();
        let kept = open_window(&state, "window-2", "ws-personal").unwrap();
        state
            .infrastructure()
            .db()
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .execute_batch("CREATE TRIGGER fail_take_over BEFORE INSERT ON closed_tabs BEGIN SELECT RAISE(ABORT,'take over failed'); END;")
            .unwrap();
        assert!(main_takes_over(&state, "window-2").is_err());
        assert!(state.session().window("window-2").is_some());
        assert_eq!(state.window_of_tab(&kept).unwrap(), "window-2");
        assert_eq!(state.window_of_tab(INITIAL_TAB_ID).unwrap(), MAIN_WINDOW_ID);
        assert_eq!(
            *state.session().edit_active_tab_id().lock().unwrap(),
            INITIAL_TAB_ID
        );
    }

    #[test]
    fn a_failed_open_leaves_no_window_behind() {
        let state = state_with_database();
        state
            .infrastructure()
            .db()
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .execute_batch("CREATE TRIGGER fail_open BEFORE INSERT ON session_tabs WHEN NEW.window_id='window-2' BEGIN SELECT RAISE(ABORT,'open failed'); END;")
            .unwrap();
        assert!(open_window(&state, "window-2", "ws-personal").is_err());
        assert!(state.session().window("window-2").is_none());
        assert_eq!(state.snapshot_tabs().len(), 1);
    }

    #[test]
    fn a_moved_tab_is_selected_in_its_new_window_and_the_old_one_keeps_a_page() {
        let state = state_with_database();
        let second = open_window(&state, "window-2", "ws-personal").unwrap();
        // Moving main's only tab leaves main with a new-tab page; the tab becomes window-2's selection.
        let source = move_tab(&state, INITIAL_TAB_ID, "window-2").unwrap();
        assert_eq!(source, MAIN_WINDOW_ID);
        assert_eq!(state.window_of_tab(INITIAL_TAB_ID).unwrap(), "window-2");
        assert_eq!(
            *state
                .session()
                .window("window-2")
                .unwrap()
                .edit_active_tab_id()
                .lock()
                .unwrap(),
            INITIAL_TAB_ID
        );
        let main = state.snapshot_packet_for(MAIN_WINDOW_ID);
        assert_eq!(main.tabs.len(), 1);
        assert_ne!(main.tabs[0].id, INITIAL_TAB_ID);
        assert!(main.tabs[0].is_active);
        let moved = state.snapshot_packet_for("window-2");
        assert_eq!(moved.tabs.len(), 2);
        assert!(moved.tabs.iter().any(|tab| tab.id == second));
        assert!(move_tab(&state, INITIAL_TAB_ID, "window-9").is_err());
    }
}
