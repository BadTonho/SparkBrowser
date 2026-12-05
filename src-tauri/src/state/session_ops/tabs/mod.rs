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

#[tauri::command]
pub async fn get_tabs_memory(
    app: AppHandle,
    state: State<'_, BrowserState>,
) -> Result<std::collections::HashMap<String, u64>, String> {
    let _operation = state.session().operation().await;
    let tabs = state
        .session()
        .edit_tabs()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let resident_tabs: Vec<_> = tabs.iter().filter(|t| !t.is_hibernated).collect();
    let mut result = std::collections::HashMap::new();
    for tab in &tabs {
        if tab.is_hibernated {
            result.insert(tab.id.clone(), 0);
        }
    }

    let isolated_workspaces = state.policies().workspace_isolation();
    let candidates: Vec<_> = resident_tabs
        .iter()
        .filter_map(|tab| {
            let label = crate::state::tab_model::webview_label_for_tab(&tab.id);
            let view = app.get_webview(&label)?;
            let source = crate::window::tab_memory::current_webview_source(&view)?;
            let environment_group = if isolated_workspaces {
                tab.workspace_id.clone()
            } else {
                String::new()
            };
            Some((tab.id.clone(), view, source, environment_group))
        })
        .collect();
    let mut resident_sources_by_environment =
        std::collections::HashMap::<String, Vec<String>>::new();
    for (_, _, source, environment_group) in &candidates {
        resident_sources_by_environment
            .entry(environment_group.clone())
            .or_default()
            .push(source.clone());
    }
    let mut measurements = tokio::task::JoinSet::new();
    for (tab_id, view, source, environment_group) in candidates {
        let sources = resident_sources_by_environment
            .get(&environment_group)
            .cloned()
            .unwrap_or_default();
        measurements.spawn(async move {
            let bytes = crate::window::tab_memory::measure_webview_memory(&view, source, sources)
                .await
                .unwrap_or(0);
            (tab_id, bytes)
        });
    }
    while let Some(measurement) = measurements.join_next().await {
        if let Ok((tab_id, bytes)) = measurement {
            result.insert(tab_id, bytes);
        }
    }
    for tab in resident_tabs {
        result.entry(tab.id.clone()).or_insert(0);
    }
    Ok(result)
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
