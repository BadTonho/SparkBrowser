//! Tab operations of a session: the list, the order, pinning and keeping the committed state in step.
mod hibernation;
mod lifecycle;
mod links;

pub use hibernation::*;
pub use lifecycle::*;
pub(super) use lifecycle::{create_tab_inner, create_tab_inner_ext, switch_tab_inner, TabProfile};
pub use links::*;

use crate::database::tab_usage_repo;
use crate::state::browser_state::{BrowserState, TabSnapshot, DEFAULT_HOME_URL};
use crate::state::workspace_model::DEFAULT_WORKSPACE_ID;
use crate::state::{tab_checkpoint::TabCheckpoint, tab_model::TabInfo};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn get_tabs(
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
) -> Result<TabSnapshot, String> {
    let _operation = state.session().operation().await;
    Ok(state.snapshot_packet_for(&crate::commands::access::caller_window(&webview)))
}

/// Resource policy needs activity and recency, never page addresses or titles.
#[derive(serde::Serialize)]
pub struct MemoryTab {
    id: String,
    is_active: bool,
    is_visible: bool,
    is_hibernated: bool,
    is_pinned: bool,
    last_active_epoch: u64,
    activity: crate::state::tab_model::TabActivity,
}

impl From<TabInfo> for MemoryTab {
    fn from(tab: TabInfo) -> Self {
        Self {
            id: tab.id,
            is_active: tab.is_active,
            is_visible: tab.is_visible,
            is_hibernated: tab.is_hibernated,
            is_pinned: tab.is_pinned,
            last_active_epoch: tab.last_active_epoch,
            activity: tab.activity,
        }
    }
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum MemorySnapshot {
    Values(crate::window::tab_memory::Readings),
    Policy {
        memory: crate::window::tab_memory::Readings,
        tabs: Vec<MemoryTab>,
    },
}

#[tauri::command]
pub async fn get_tabs_memory(
    app: AppHandle,
    state: State<'_, BrowserState>,
    sampler: State<'_, crate::window::tab_memory::Sampler>,
    policy: Option<bool>,
) -> Result<MemorySnapshot, String> {
    let ids = state
        .snapshot_tabs()
        .into_iter()
        .filter(|tab| !tab.is_hibernated)
        .map(|tab| tab.id)
        .collect();
    let readings = sampler.read(&app, ids).await?;
    let tabs = state.snapshot_tabs();
    let memory = tabs
        .iter()
        .map(|tab| {
            let bytes = if tab.is_hibernated {
                0
            } else {
                readings.get(&tab.id).copied().unwrap_or_default()
            };
            (tab.id.clone(), bytes)
        })
        .collect();
    if policy == Some(true) {
        Ok(MemorySnapshot::Policy {
            memory,
            tabs: tabs.into_iter().map(MemoryTab::from).collect(),
        })
    } else {
        Ok(MemorySnapshot::Values(memory))
    }
}

#[tauri::command]
pub async fn reorder_tabs(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    tab_ids: Vec<String>,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    TabCheckpoint::commit(&state, || {
        {
            if let Ok(mut tabs) = state.session().edit_tabs().lock() {
                let previous = std::mem::take(&mut *tabs);
                let original_ids: Vec<_> = previous.iter().map(|tab| tab.id.clone()).collect();
                let mut by_id: std::collections::HashMap<_, _> = previous
                    .into_iter()
                    .map(|tab| (tab.id.clone(), tab))
                    .collect();
                let mut ordered = Vec::with_capacity(by_id.len());
                for id in tab_ids.iter().chain(original_ids.iter()) {
                    if let Some(tab) = by_id.remove(id) {
                        ordered.push(tab);
                    }
                }
                *tabs = ordered;
            }
        }

        Ok(())
    })?;
    reconcile_committed(&app, &state);
    Ok(crate::state::publish::publish_tabs(
        &app, &state, &window_id,
    ))
}

#[tauri::command]
pub async fn move_tab_to_workspace(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    tab_id: String,
    workspace_id: String,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    TabCheckpoint::commit(&state, || {
        state.move_tab(&tab_id, &workspace_id)?;

        Ok(())
    })?;
    // Reconciliation compares the actual resident profile with committed metadata.
    reconcile_committed(&app, &state);
    Ok(crate::state::publish::publish_tabs(
        &app, &state, &window_id,
    ))
}

#[tauri::command]
pub fn set_ask_download_destination(state: State<'_, BrowserState>, enabled: bool) {
    state.policies().set_ask_download_destination(enabled);
}

#[tauri::command]
pub async fn set_tab_pinned(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    tab_id: String,
    pinned: bool,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    TabCheckpoint::commit(&state, || {
        state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or("Tab was not found")?
            .is_pinned = pinned;
        Ok(())
    })?;
    reconcile_committed(&app, &state);
    Ok(crate::state::publish::publish_tabs(
        &app, &state, &window_id,
    ))
}

/// A committed session remains authoritative if native reconciliation fails.
pub(super) fn reconcile_committed(app: &AppHandle, state: &BrowserState) {
    reconcile_committed_with_bounds(app, state, None);
}

fn reconcile_committed_with_bounds(
    app: &AppHandle,
    state: &BrowserState,
    previous: Option<&[(String, crate::state::browser_state::ViewportBounds)]>,
) {
    for (owner, window_id) in crate::window::fullscreen::all(app) {
        let selected = state
            .session()
            .window(&window_id)
            .and_then(|window| window.active_tab_id().lock().ok().map(|id| id.clone()))
            .map(|id| crate::state::tab_model::webview_label_for_tab(&id));
        if selected.as_deref() != Some(owner.as_str()) {
            crate::window::fullscreen::exit(app, &owner, true);
        }
    }
    if let Err(error) = crate::window::sync_webviews_after_selection(app, state, previous) {
        crate::error_log::ignored(crate::security::emit_shell(
            app,
            "browser-error",
            format!("The session was saved, but a page could not be displayed: {error}"),
        ));
    }
}

fn finish_change(
    app: &AppHandle,
    state: &BrowserState,
    before: TabCheckpoint,
    changed: Result<bool, String>,
) -> Result<(), String> {
    match changed.and_then(|changed| {
        if changed {
            state.persist_session()?;
        }
        Ok(changed)
    }) {
        Ok(true) => reconcile_committed(app, state),
        Ok(false) => {}
        Err(error) => {
            before.restore(state)?;
            return Err(error);
        }
    }
    Ok(())
}
