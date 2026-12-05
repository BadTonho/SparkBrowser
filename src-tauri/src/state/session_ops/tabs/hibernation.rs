//! Hibernating tabs to free memory, and waking them again.
use super::*;

#[tauri::command]
pub async fn hibernate_tab(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    tab_id: String,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    let before = TabCheckpoint::capture(&state)?;
    let changed = (|| -> Result<bool, String> {
        if state.active_tab_ids().contains(&tab_id) {
            return Err("Cannot hibernate the currently active tab".to_string());
        }

        if let Ok(mut tabs) = state.session().edit_tabs().lock() {
            if let Some(tab) = tabs.iter_mut().find(|t| t.id == tab_id) {
                if tab.protected_from_hibernation() {
                    return Err("This tab is protected from hibernation".into());
                }
                tab.is_hibernated = true;
            }
        }

        Ok(true)
    })();
    finish_change(&app, &state, before, changed)?;

    let snapshot = crate::state::publish::publish_tabs(&app, &state, &window_id);
    crate::security::emit_shell_all(
        &app,
        "privacy-stats-updated",
        state.snapshot_privacy_stats(),
    );

    Ok(snapshot)
}

/// Wakes a hibernated tab without selecting it: the page reloads in a hidden view.
pub(crate) async fn wake_tab(app: &AppHandle, tab_id: &str) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let before = TabCheckpoint::capture(&state)?;
    let changed = (|| -> Result<bool, String> {
        let mut tabs = state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?;
        let tab = tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .ok_or("Tab not found")?;
        let was = tab.is_hibernated;
        tab.is_hibernated = false;
        Ok(was)
    })();
    finish_change(app, &state, before, changed)?;
    crate::window::webview_manager::wake_tab_webview(app, tab_id)?;
    if let Ok(window_id) = state.window_of_tab(tab_id) {
        crate::state::publish::publish_tabs(app, &state, &window_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn hibernate_inactive_tabs(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    min_idle_secs: Option<u64>,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    let before = TabCheckpoint::capture(&state)?;
    let changed = (|| -> Result<bool, String> {
        let threshold = min_idle_secs.unwrap_or(0);
        let now = TabInfo::current_epoch_secs();
        let active_ids = state.active_tab_ids();

        let mut changed = false;
        if let Ok(mut tabs) = state.session().edit_tabs().lock() {
            for tab in tabs.iter_mut() {
                if !active_ids.contains(&tab.id)
                    && !tab.protected_from_hibernation()
                    && !tab.is_hibernated
                    && now.saturating_sub(tab.last_active_epoch) >= threshold
                {
                    tab.is_hibernated = true;
                    changed = true;
                }
            }
        }

        changed |= crate::state::memory_policy::enforce_resident_limit(
            &mut state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?,
            state.session().effective_resident_limit(),
            &state
                .session()
                .edit_hibernation_exemptions()
                .lock()
                .map_err(|e| e.to_string())?,
        ) > 0;
        Ok(changed)
    })();
    finish_change(&app, &state, before, changed)?;
    let snapshot = crate::state::publish::publish_tabs(&app, &state, &window_id);
    crate::security::emit_shell_all(
        &app,
        "privacy-stats-updated",
        state.snapshot_privacy_stats(),
    );

    Ok(snapshot)
}

/// Puts the tabs of the workspaces the window is not showing to sleep (see
/// `memory_policy::hibernate_other_workspaces`). The shell asks for it a moment after a workspace switch.
#[tauri::command]
pub async fn hibernate_other_workspaces(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    let before = TabCheckpoint::capture(&state)?;
    let changed = (|| -> Result<bool, String> {
        let active_workspace = state
            .session()
            .window(&window_id)
            .ok_or("windows.not_found")?
            .active_workspace_id()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let exemptions = state
            .session()
            .edit_hibernation_exemptions()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let hibernated = crate::state::memory_policy::hibernate_other_workspaces(
            &mut state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?,
            &window_id,
            &active_workspace,
            &exemptions,
        );
        Ok(hibernated > 0)
    })();
    finish_change(&app, &state, before, changed)?;
    let snapshot = crate::state::publish::publish_tabs(&app, &state, &window_id);
    crate::security::emit_shell_all(
        &app,
        "privacy-stats-updated",
        state.snapshot_privacy_stats(),
    );
    Ok(snapshot)
}

#[tauri::command]
pub async fn auto_hibernate_inactive_tabs(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    mode: String,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let _operation = state.session().operation().await;
    let before = TabCheckpoint::capture(&state)?;
    let changed = (|| -> Result<bool, String> {
        const FIVE_HOURS_SECS: u64 = 5 * 60 * 60;
        let mode = match mode.as_str() {
            "5" => Some((5 * 60, false)),
            "10" => Some((10 * 60, false)),
            "30" => Some((30 * 60, false)),
            "auto" => Some((10 * 60, true)),
            "off" => None,
            _ => return Err("Invalid automatic hibernation mode".to_string()),
        };

        let Some((regular_threshold, adaptive)) = mode else {
            let changed = crate::state::memory_policy::enforce_resident_limit(
                &mut state
                    .session()
                    .edit_tabs()
                    .lock()
                    .map_err(|e| e.to_string())?,
                state.session().effective_resident_limit(),
                &state
                    .session()
                    .edit_hibernation_exemptions()
                    .lock()
                    .map_err(|e| e.to_string())?,
            );
            return Ok(changed > 0);
        };

        let now = TabInfo::current_epoch_secs();
        let exemptions = state
            .session()
            .edit_hibernation_exemptions()
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let active_ids = state.active_tab_ids();
        let mut frequent_tabs = std::collections::HashSet::new();

        if adaptive {
            if let Ok(db_guard) = state.infrastructure().db().lock() {
                if let Some(conn) = db_guard.as_ref() {
                    tab_usage_repo::prune_expired(conn, now)?;
                    frequent_tabs = tab_usage_repo::frequent_tab_ids(conn, now)?;
                }
            }
        }

        let mut changed = false;
        if let Ok(mut tabs) = state.session().edit_tabs().lock() {
            for tab in tabs.iter_mut() {
                if active_ids.contains(&tab.id)
                    || tab.is_hibernated
                    || tab.protected_from_hibernation()
                    || crate::state::tab_model::hibernation_domain_matches(&tab.url, &exemptions)
                {
                    continue;
                }
                let threshold = if adaptive && frequent_tabs.contains(&tab.id) {
                    FIVE_HOURS_SECS
                } else {
                    regular_threshold
                };
                if now.saturating_sub(tab.last_active_epoch) >= threshold {
                    tab.is_hibernated = true;
                    changed = true;
                }
            }
        }

        changed |= crate::state::memory_policy::enforce_resident_limit(
            &mut state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?,
            state.session().effective_resident_limit(),
            &exemptions,
        ) > 0;
        Ok(changed)
    })();
    finish_change(&app, &state, before, changed)?;
    let snapshot = crate::state::publish::publish_tabs(&app, &state, &window_id);
    crate::security::emit_shell_all(
        &app,
        "privacy-stats-updated",
        state.snapshot_privacy_stats(),
    );
    Ok(snapshot)
}

#[tauri::command]
pub async fn set_resident_limit(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    limit: usize,
    enforce: Option<bool>,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    if !(1..=100).contains(&limit) {
        return Err("Resident limit must be between 1 and 100".into());
    }
    let _operation = state.session().operation().await;
    TabCheckpoint::commit(&state, || {
        state.session().set_resident_limit(limit);
        state
            .session()
            .set_resident_limit_enforced(enforce.unwrap_or(true));
        Ok(())
    })?;
    reconcile_committed(&app, &state);
    Ok(crate::state::publish::publish_tabs(
        &app, &state, &window_id,
    ))
}

#[tauri::command]
pub async fn set_hibernation_exemptions(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    domains: Vec<String>,
) -> Result<TabSnapshot, String> {
    let window_id = crate::commands::access::caller_window(&webview);
    if domains.len() > 256 {
        return Err("settings.invalid_hibernation_domain".into());
    }
    let mut normalized = Vec::with_capacity(domains.len());
    for domain in domains {
        let domain = crate::state::tab_model::normalize_hibernation_domain(&domain)?;
        if !normalized.contains(&domain) {
            normalized.push(domain);
        }
    }
    normalized.sort();

    let _operation = state.session().operation().await;
    let previous = state
        .session()
        .edit_hibernation_exemptions()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    *state
        .session()
        .edit_hibernation_exemptions()
        .lock()
        .map_err(|e| e.to_string())? = normalized;
    if let Err(error) = TabCheckpoint::commit(&state, || Ok(())) {
        *state
            .session()
            .edit_hibernation_exemptions()
            .lock()
            .map_err(|e| e.to_string())? = previous;
        return Err(error);
    }
    reconcile_committed(&app, &state);
    Ok(crate::state::publish::publish_tabs(
        &app, &state, &window_id,
    ))
}
