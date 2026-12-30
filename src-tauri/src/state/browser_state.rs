use crate::database::history_repo::record_visit;
use crate::database::session_repo::save_session_tabs;
use crate::privacy::adblock_engine::PrivacyStats;
use crate::state::tab_model::TabInfo;
use serde::{Deserialize, Serialize};

pub const DEFAULT_HOME_URL: &str = crate::window::new_tab::URL;
pub const INITIAL_TAB_ID: &str = "tab-1";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub right_inset: f64,
}

/// Where a window's tab bar sits inside its own client area (logical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TabBarBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for ViewportBounds {
    fn default() -> Self {
        Self {
            x: 276.0,
            y: 46.0,
            width: 996.0,
            height: 766.0,
            right_inset: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TabSnapshot {
    pub revision: u64,
    /// The window this snapshot is for; it lists only that window's tabs.
    pub window_id: String,
    pub tabs: Vec<TabInfo>,
    pub split_layout: Option<super::split_layout::SplitLayout>,
}

#[derive(Default)]
pub struct BrowserState {
    infrastructure: super::domains::infrastructure::Infrastructure,
    policies: super::domains::policies::Policies,
    security: super::domains::security::Security,
    session: super::domains::session::Session,
    surfaces: super::domains::surfaces::Surfaces,
}

impl BrowserState {
    pub(crate) fn infrastructure(&self) -> &super::domains::infrastructure::Infrastructure {
        &self.infrastructure
    }
    pub(crate) fn policies(&self) -> &super::domains::policies::Policies {
        &self.policies
    }
    pub(crate) fn security(&self) -> &super::domains::security::Security {
        &self.security
    }
    pub(crate) fn session(&self) -> &super::domains::session::Session {
        &self.session
    }
    pub(crate) fn surfaces(&self) -> &super::domains::surfaces::Surfaces {
        &self.surfaces
    }
}

impl BrowserState {
    /// Select a tab and its workspace together, without navigating its WebView.
    pub(in crate::state) fn select_tab(&self, tab_id: &str) -> Result<TabInfo, String> {
        let window_id = self.window_of_tab(tab_id)?;
        let window = self
            .session()
            .window(&window_id)
            .ok_or("windows.not_found")?;
        let mut active = window
            .edit_active_tab_id()
            .lock()
            .map_err(|e| e.to_string())?;
        let mut tabs = self
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?;
        let index = tabs
            .iter()
            .position(|tab| tab.id == tab_id)
            .ok_or("Tab was not found")?;
        let mut workspace = window
            .edit_active_workspace_id()
            .lock()
            .map_err(|e| e.to_string())?;
        {
            let mut layouts = self
                .session()
                .edit_split_layouts()
                .lock()
                .map_err(|e| e.to_string())?;
            layouts.retain(|_, layout| {
                layout.normalize(&tabs);
                layout.valid(&tabs)
            });
            if let Some(layout) = layouts.get_mut(&tabs[index].workspace_id) {
                layout.focus_tab(tab_id);
            }
        }
        let now = TabInfo::current_epoch_secs();
        for tab in tabs.iter_mut().filter(|tab| tab.window_id == window_id) {
            if tab.id == *active || tab.id == tab_id {
                tab.last_active_epoch = now;
            }
            tab.is_active = tab.id == tab_id;
        }
        tabs[index].is_hibernated = false;
        *active = tab_id.to_string();
        *workspace = tabs[index].workspace_id.clone();
        Ok(tabs[index].clone())
    }

    pub(in crate::state) fn move_tab(
        &self,
        tab_id: &str,
        workspace_id: &str,
    ) -> Result<(), String> {
        if !self
            .session()
            .edit_workspaces()
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .any(|ws| ws.id == workspace_id)
        {
            return Err("Destination workspace was not found".into());
        }
        let window_id = self.window_of_tab(tab_id)?;
        let window = self
            .session()
            .window(&window_id)
            .ok_or("windows.not_found")?;
        let active = window
            .edit_active_tab_id()
            .lock()
            .map_err(|e| e.to_string())?;
        let mut tabs = self
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?;
        let index = tabs
            .iter()
            .position(|tab| tab.id == tab_id)
            .ok_or("Tab was not found")?;
        if tabs[index].workspace_id == workspace_id {
            return Ok(());
        }
        {
            let mut layouts = self
                .session()
                .edit_split_layouts()
                .lock()
                .map_err(|e| e.to_string())?;
            layouts.retain(|_, layout| {
                layout.normalize(&tabs);
                if layout.workspace_id == tabs[index].workspace_id {
                    layout.remove_member(tab_id)
                } else {
                    true
                }
            });
            tabs[index].workspace_id = workspace_id.to_string();
            for layout in layouts.values_mut() {
                layout.normalize(&tabs);
            }
            if *active == tab_id {
                if let Some(layout) = layouts.get_mut(workspace_id) {
                    layout.focus_tab(tab_id);
                }
            }
        }
        if *active == tab_id {
            *window
                .edit_active_workspace_id()
                .lock()
                .map_err(|e| e.to_string())? = workspace_id.to_string();
        }
        Ok(())
    }

    /// Every open window with where it sits and what it shows, in creation order.
    pub(crate) fn window_records(
        &self,
    ) -> Vec<crate::database::session_windows_repo::WindowRecord> {
        self.session()
            .window_ids()
            .into_iter()
            .filter_map(|id| {
                let window = self.session().window(&id)?;
                let mut record = self.surfaces().window_geometry(&id).unwrap_or_default();
                record.id = id;
                record.active_tab_id = window.edit_active_tab_id().lock().ok().map(|v| v.clone());
                record.active_workspace_id = window
                    .edit_active_workspace_id()
                    .lock()
                    .ok()
                    .map(|v| v.clone());
                Some(record)
            })
            .collect()
    }

    /// The tab every open window has selected.
    pub(crate) fn active_tab_ids(&self) -> Vec<String> {
        self.session()
            .window_ids()
            .iter()
            .filter_map(|id| self.session().window(id))
            .filter_map(|window| window.edit_active_tab_id().lock().ok().map(|id| id.clone()))
            .collect()
    }

    /// True when the tab is the one its own window has selected.
    pub(crate) fn is_active_tab(&self, tab_id: &str) -> bool {
        self.window_of_tab(tab_id)
            .ok()
            .and_then(|window| self.session().window(&window))
            .is_some_and(|window| {
                window
                    .edit_active_tab_id()
                    .lock()
                    .is_ok_and(|id| *id == tab_id)
            })
    }

    /// The workspace selected in the window that shows the tab.
    pub(crate) fn active_workspace_of_tab(&self, tab_id: &str) -> Option<String> {
        let window = self.window_of_tab(tab_id).ok()?;
        let id = self
            .session()
            .window(&window)?
            .edit_active_workspace_id()
            .lock()
            .ok()?
            .clone();
        Some(id)
    }

    /// The window that shows a tab.
    pub(crate) fn window_of_tab(&self, tab_id: &str) -> Result<String, String> {
        self.session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .find(|tab| tab.id == tab_id)
            .map(|tab| tab.window_id.clone())
            .ok_or_else(|| "Tab was not found".to_string())
    }

    /// Returns a cloned snapshot of all tabs with `is_active` synchronized.
    pub fn snapshot_tabs(&self) -> Vec<TabInfo> {
        let mut active_by_window = std::collections::HashMap::new();
        for id in self.session().window_ids() {
            if let Some(window) = self.session().window(&id) {
                let Ok(active) = window.edit_active_tab_id().lock() else {
                    return Vec::new();
                };
                active_by_window.insert(id, active.clone());
            }
        }

        if let Ok(mut tabs) = self.session().edit_tabs().lock() {
            for tab in tabs.iter_mut() {
                tab.is_active = active_by_window.get(&tab.window_id) == Some(&tab.id);
            }
            return tabs.clone();
        }
        Vec::new()
    }

    /// Saves the current tab list into SQLite for automatic session restoration.
    pub fn snapshot_packet(&self) -> TabSnapshot {
        self.snapshot_packet_for(crate::state::tab_model::MAIN_WINDOW_ID)
    }

    /// The tabs and split layout of one window.
    pub fn snapshot_packet_for(&self, window_id: &str) -> TabSnapshot {
        let mut revision = self.session().edit_snapshot_revision().guard();
        crate::error_log::ignored(self.refresh_visible_tabs());
        let tabs: Vec<_> = self
            .snapshot_tabs()
            .into_iter()
            .filter(|tab| tab.window_id == window_id)
            .collect();
        *revision += 1;
        TabSnapshot {
            revision: *revision,
            window_id: window_id.to_string(),
            tabs,
            split_layout: self.current_split_in(window_id),
        }
    }

    /// Snapshots every open window in a single pass, avoiding O(W * T) clones and normalizations.
    pub fn snapshot_packets_all(&self) -> Vec<(String, TabSnapshot)> {
        let mut revision = self.session().edit_snapshot_revision().guard();
        crate::error_log::ignored(self.refresh_visible_tabs());
        let window_ids = self.session().window_ids();
        let mut by_window: std::collections::HashMap<String, Vec<TabInfo>> =
            std::collections::HashMap::with_capacity(window_ids.len());
        for tab in self.snapshot_tabs() {
            by_window
                .entry(tab.window_id.clone())
                .or_default()
                .push(tab);
        }
        window_ids
            .into_iter()
            .map(|id| {
                *revision += 1;
                let tabs = by_window.remove(&id).unwrap_or_default();
                let snapshot = TabSnapshot {
                    revision: *revision,
                    window_id: id.clone(),
                    tabs,
                    split_layout: self.current_split_in(&id),
                };
                (id, snapshot)
            })
            .collect()
    }

    pub fn persist_session(&self) -> Result<(), String> {
        self.persist_tab_change(&[], None)
    }

    pub fn persist_tab_change(
        &self,
        closed: &[crate::database::closed_tabs_repo::ClosedTab],
        reopened: Option<i64>,
    ) -> Result<(), String> {
        self.persist_change(closed, reopened, None, None, |_| Ok(()))
    }

    pub(in crate::state) fn persist_tab_closure(
        &self,
        closed: &[crate::database::closed_tabs_repo::ClosedTab],
        previous: &[TabInfo],
        closed_ids: &[String],
    ) -> Result<(), String> {
        use std::collections::{HashMap, HashSet};

        let closed_ids: HashSet<_> = closed_ids.iter().map(String::as_str).collect();
        let mut predecessors = HashMap::new();
        let mut anchors = HashMap::new();
        for tab in previous {
            let list = (tab.window_id.as_str(), tab.workspace_id.as_str());
            let id = tab.id.as_str();
            if closed_ids.contains(id) {
                anchors.insert(id, predecessors.get(&list).copied().unwrap_or(""));
            } else {
                predecessors.insert(list, id);
            }
        }
        self.persist_change(closed, None, None, None, |conn| {
            crate::database::tab_dividers_repo::reanchor(conn, &anchors)
                .map_err(|error| format!("Saving tab dividers while closing tabs: {error}"))
        })
    }

    pub fn persist_run_checkpoint(
        &self,
        checkpoint: crate::database::recovery_repo::RunCheckpoint,
    ) -> Result<(), String> {
        self.persist_change(&[], None, Some(checkpoint), None, |_| Ok(()))
    }

    pub(crate) fn persist_clean_exit(
        &self,
        deadline: &crate::shutdown::Deadline,
    ) -> Result<(), String> {
        // Recheck inside the SQLite transaction so a late checkpoint rolls back with its session.
        self.persist_change(
            &[],
            None,
            Some(crate::database::recovery_repo::RunCheckpoint::CleanExit),
            None,
            |_| deadline.check(),
        )
    }

    pub fn persist_activated_session(
        &self,
        activation: Option<(&str, bool)>,
    ) -> Result<(), String> {
        self.persist_session_transaction(activation, |_| Ok(()))
    }

    pub(in crate::state) fn persist_session_transaction(
        &self,
        activation: Option<(&str, bool)>,
        extra: impl FnOnce(&rusqlite::Connection) -> Result<(), String>,
    ) -> Result<(), String> {
        self.persist_change(&[], None, None, activation, extra)
    }

    fn persist_change(
        &self,
        closed: &[crate::database::closed_tabs_repo::ClosedTab],
        reopened: Option<i64>,
        checkpoint: Option<crate::database::recovery_repo::RunCheckpoint>,
        activation: Option<(&str, bool)>,
        extra: impl FnOnce(&rusqlite::Connection) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut span = self.infrastructure().diagnostics().span("session.persist");
        self.refresh_visible_tabs()?;
        let snapshot = self.snapshot_tabs();
        if checkpoint.is_some()
            && (snapshot.is_empty()
                || snapshot.iter().filter(|tab| tab.is_active).count()
                    != self.session().window_ids().len())
        {
            return Err("recovery.invalid_session: Missing active tab".into());
        }
        let windows = self.window_records();
        let layouts = self
            .session()
            .edit_split_layouts()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let db_guard = self
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db_guard.as_ref().ok_or("Session database is not ready")?;
        let before = conn.total_changes();
        let result = (|| {
            let transaction = conn.unchecked_transaction().map_err(|e| e.to_string())?;
            save_session_tabs(&transaction, &snapshot)?;
            crate::database::session_windows_repo::save_session_windows(&transaction, &windows)?;
            crate::database::split_repo::save(&transaction, &layouts)?;
            if let Some((tab_id, reset)) = activation {
                if reset {
                    crate::database::tab_usage_repo::reset_tab_history(&transaction, tab_id)?;
                }
                crate::database::tab_usage_repo::record_activation(
                    &transaction,
                    tab_id,
                    TabInfo::current_epoch_secs(),
                )?;
            }
            if !closed.is_empty() {
                crate::database::closed_tabs_repo::append(
                    &transaction,
                    closed,
                    crate::state::tab_model::TabInfo::current_epoch_secs() as i64,
                )?;
            }
            if let Some(id) = reopened {
                crate::database::closed_tabs_repo::consume(&transaction, id)?;
            }
            if let Some(checkpoint) = checkpoint {
                crate::database::recovery_repo::checkpoint(&transaction, checkpoint)?;
            }
            extra(&transaction)?;
            transaction.commit().map_err(|e| e.to_string())
        })();
        span.finish(result.is_ok(), conn.total_changes().saturating_sub(before));
        result
    }

    /// Records a visited URL into the SQLite browsing history table.
    pub fn record_history_visit(&self, title: &str, url: &str) -> Result<(), String> {
        let db = self
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let retention = crate::database::history_repo::HistoryRetention::from_months(
            self.policies().history_retention_months(),
        );
        record_visit(
            db.as_ref().ok_or("History database is not ready")?,
            title,
            url,
            retention,
        )
    }

    /// Gives the latest recorded visit of `url` the title the page reported.
    pub fn retitle_history_visit(&self, title: &str, url: &str) -> Result<(), String> {
        let db = self
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        crate::database::history_repo::retitle_latest_visit(
            db.as_ref().ok_or("History database is not ready")?,
            url,
            title,
        )
    }

    /// Computes a snapshot of current privacy & RAM hibernation metrics.
    pub fn snapshot_privacy_stats(&self) -> PrivacyStats {
        let shield_enabled = self
            .policies()
            .shield_enabled()
            .lock()
            .map(|s| *s)
            .unwrap_or(true);
        let blocked_count = self
            .policies()
            .blocked_count()
            .lock()
            .map(|c| *c)
            .unwrap_or(0);
        let hibernated_tabs_count = self
            .session()
            .edit_tabs()
            .lock()
            .map(|tabs| tabs.iter().filter(|t| t.is_hibernated).count())
            .unwrap_or(0);

        PrivacyStats {
            auto_skip_ads_enabled: self.policies().auto_skip_ads_enabled(),
            shield_enabled,
            blocked_count,
            hibernated_tabs_count,
            supports_live_policy_updates: cfg!(windows),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_a_tab_synchronizes_workspace_and_wakes_only_that_tab() {
        let state = BrowserState::default();
        let mut work = TabInfo::new(
            "tab-2".into(),
            "https://example.test/work".into(),
            "ws-work".into(),
            false,
        );
        work.is_hibernated = true;
        state.session().edit_tabs().lock().unwrap().push(work);
        let selected = state.select_tab("tab-2").unwrap();
        assert!(!selected.is_hibernated);
        assert_eq!(
            *state.session().edit_active_workspace_id().lock().unwrap(),
            "ws-work"
        );
        let tabs = state.snapshot_tabs();
        assert_eq!(tabs.iter().filter(|tab| tab.is_active).count(), 1);
        assert_eq!(tabs.iter().find(|tab| tab.is_active).unwrap().id, "tab-2");
        assert!(tabs.iter().all(|tab| tab.last_active_epoch > 0));
    }

    #[test]
    fn moving_active_tab_keeps_workspace_selection_consistent() {
        let state = BrowserState::default();
        state.move_tab(INITIAL_TAB_ID, "ws-work").unwrap();
        assert_eq!(
            *state.session().edit_active_workspace_id().lock().unwrap(),
            "ws-work"
        );
        assert_eq!(state.snapshot_tabs()[0].workspace_id, "ws-work");
        assert!(state.move_tab(INITIAL_TAB_ID, "missing").is_err());
        assert!(state.select_tab("missing").is_err());
        assert_eq!(
            *state.session().edit_active_tab_id().lock().unwrap(),
            INITIAL_TAB_ID
        );
        assert_eq!(
            *state.session().edit_active_workspace_id().lock().unwrap(),
            "ws-work"
        );
    }

    fn tab_in(id: &str, window: &str, workspace: &str) -> TabInfo {
        let mut tab = TabInfo::new(
            id.into(),
            "https://example.test/".into(),
            workspace.into(),
            false,
        );
        tab.window_id = window.into();
        tab
    }

    #[test]
    fn each_window_selects_its_own_tab_without_touching_the_others() {
        let state = BrowserState::default();
        state
            .session()
            .open_window("window-2", "tab-2".into(), "ws-personal".into())
            .unwrap();
        {
            let mut tabs = state.session().edit_tabs().lock().unwrap();
            tabs.push(tab_in("tab-2", "window-2", "ws-personal"));
            tabs.push(tab_in("tab-3", "window-2", "ws-personal"));
        }
        state.select_tab("tab-3").unwrap();
        let tabs = state.snapshot_tabs();
        assert_eq!(tabs.iter().filter(|t| t.is_active).count(), 2);
        assert!(tabs.iter().find(|t| t.id == "tab-3").unwrap().is_active);
        assert!(
            tabs.iter()
                .find(|t| t.id == INITIAL_TAB_ID)
                .unwrap()
                .is_active
        );
        assert_eq!(
            *state
                .session()
                .window("window-2")
                .unwrap()
                .edit_active_tab_id()
                .lock()
                .unwrap(),
            "tab-3"
        );
        assert_eq!(
            *state.session().edit_active_tab_id().lock().unwrap(),
            INITIAL_TAB_ID
        );
    }

    #[test]
    fn windows_choose_workspaces_independently_and_list_only_their_tabs() {
        let state = BrowserState::default();
        state
            .session()
            .open_window("window-2", "tab-2".into(), "ws-personal".into())
            .unwrap();
        state
            .session()
            .edit_tabs()
            .lock()
            .unwrap()
            .push(tab_in("tab-2", "window-2", "ws-work"));
        state.select_tab("tab-2").unwrap();
        assert_eq!(
            *state
                .session()
                .window("window-2")
                .unwrap()
                .edit_active_workspace_id()
                .lock()
                .unwrap(),
            "ws-work"
        );
        assert_eq!(
            *state.session().edit_active_workspace_id().lock().unwrap(),
            "ws-personal"
        );
        assert_eq!(state.snapshot_packet().tabs.len(), 1);
        let second = state.snapshot_packet_for("window-2");
        assert_eq!(second.window_id, "window-2");
        assert_eq!(
            second
                .tabs
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["tab-2"]
        );
        assert!(state.session().close_window("main").is_err());
        state.session().close_window("window-2").unwrap();
        assert!(state.session().window("window-2").is_none());
    }

    #[test]
    fn session_database_errors_are_reported() {
        assert!(BrowserState::default().persist_session().is_err());
    }
}
