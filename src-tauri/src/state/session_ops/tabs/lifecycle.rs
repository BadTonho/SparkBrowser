//! Creating, switching to and closing tabs.
use super::*;

#[tauri::command]
pub async fn create_tab(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    url: Option<String>,
    search_engine: Option<String>,
    side: Option<crate::state::split_docking::DockSide>,
) -> Result<TabSnapshot, String> {
    let mut span = state.infrastructure().diagnostics().span("tabs.create");
    let _operation = state.session().operation().await;
    let window_id = crate::commands::access::caller_window(&webview);
    let result = create_tab_inner(&app, &state, url, search_engine, side, &window_id);
    span.finish(result.is_ok(), 0);
    result
}

#[tauri::command]
pub async fn create_ephemeral_tab(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    url: Option<String>,
    search_engine: Option<String>,
) -> Result<TabSnapshot, String> {
    let mut span = state
        .infrastructure()
        .diagnostics()
        .span("tabs.create_ephemeral");
    let _operation = state.session().operation().await;
    let result = create_tab_inner_ext(
        &app,
        &state,
        url,
        search_engine,
        None,
        TabProfile {
            is_ephemeral: true,
            window_id: Some(crate::commands::access::caller_window(&webview)),
            ..Default::default()
        },
    );
    span.finish(result.is_ok(), 0);
    result
}

/// Opens an address in a new, active tab of a window. The caller holds the tab operation.
pub(crate) fn open_url_in_window(
    app: &AppHandle,
    state: &BrowserState,
    url: &str,
    window_id: &str,
) -> Result<(), String> {
    create_tab_inner(app, state, Some(url.to_string()), None, None, window_id).map(drop)
}

pub(in crate::state::session_ops) fn create_tab_inner(
    app: &AppHandle,
    state: &BrowserState,
    url: Option<String>,
    search_engine: Option<String>,
    side: Option<crate::state::split_docking::DockSide>,
    window_id: &str,
) -> Result<TabSnapshot, String> {
    create_tab_inner_ext(
        app,
        state,
        url,
        search_engine,
        side,
        TabProfile {
            window_id: Some(window_id.to_string()),
            ..Default::default()
        },
    )
}

#[derive(Default)]
pub(in crate::state::session_ops) struct TabProfile {
    pub is_ephemeral: bool,
    pub container_id: Option<String>,
    pub workspace_id: Option<String>,
    /// The window that opens the tab; the main window when not given.
    pub window_id: Option<String>,
    /// When set, the new tab opens right after this tab (Chrome-style opener ordering).
    pub opener_tab_id: Option<String>,
}

pub(in crate::state::session_ops) fn create_tab_inner_ext(
    app: &AppHandle,
    state: &BrowserState,
    url: Option<String>,
    search_engine: Option<String>,
    side: Option<crate::state::split_docking::DockSide>,
    profile: TabProfile,
) -> Result<TabSnapshot, String> {
    let TabProfile {
        is_ephemeral,
        container_id,
        workspace_id,
        window_id,
        opener_tab_id,
    } = profile;
    let window_id =
        window_id.unwrap_or_else(|| crate::state::tab_model::MAIN_WINDOW_ID.to_string());
    let window = state
        .session()
        .window(&window_id)
        .ok_or("windows.not_found")?;
    let raw_target = url.unwrap_or_else(|| DEFAULT_HOME_URL.to_string());
    let resolved_url = crate::window::url_input::resolve_browser_input(
        app,
        &raw_target,
        search_engine.as_deref().unwrap_or("google"),
    )?
    .to_string();
    let shield_enabled = *state
        .policies()
        .shield_enabled()
        .lock()
        .map_err(|e| e.to_string())?;
    if crate::privacy::adblock_engine::site_is_protected(state, &resolved_url)
        && crate::privacy::adblock_engine::should_block_url(&resolved_url, shield_enabled)
    {
        return Err("Navigation blocked by the privacy shield".to_string());
    }

    let new_tab_id = {
        let mut counter = state
            .session()
            .edit_next_tab_counter()
            .lock()
            .map_err(|e| e.to_string())?;
        let id = format!("tab-{}", *counter);
        *counter += 1;
        id
    };

    let active_ws_id = workspace_id.unwrap_or_else(|| {
        window
            .edit_active_workspace_id()
            .lock()
            .map(|ws| ws.clone())
            .unwrap_or_else(|_| DEFAULT_WORKSPACE_ID.to_string())
    });

    TabCheckpoint::commit_with_activation(state, Some((&new_tab_id, true)), || {
        let mut tab_info = if is_ephemeral {
            TabInfo::new_ephemeral(new_tab_id.clone(), resolved_url.clone(), active_ws_id, true)
        } else {
            TabInfo::new(new_tab_id.clone(), resolved_url.clone(), active_ws_id, true)
        };
        if !is_ephemeral {
            tab_info.container_id = container_id;
        }
        tab_info.window_id.clone_from(&window_id);
        {
            let mut tabs = state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?;
            if let Some(opener) = opener_tab_id.as_deref() {
                super::links::insert_after_opener(&mut tabs, opener, tab_info);
            } else {
                tabs.push(tab_info);
            }
        }
        if let Some(side) = side {
            if let Some(layout) = state
                .session()
                .edit_split_layouts()
                .lock()
                .map_err(|e| e.to_string())?
                .get_mut(
                    &*window
                        .edit_active_workspace_id()
                        .lock()
                        .map_err(|e| e.to_string())?,
                )
            {
                layout.group_mut(side).push(new_tab_id.clone());
            }
        }
        state.select_tab(&new_tab_id)?;
        Ok(())
    })?;
    reconcile_committed(app, state);

    let snapshot = crate::state::publish::publish_tabs(app, state, &window_id);
    crate::error_log::ignored(crate::security::emit_shell_to(
        app,
        &window_id,
        "content-url-changed",
        &resolved_url,
    ));

    Ok(snapshot)
}

#[tauri::command]
pub async fn switch_tab(
    app: AppHandle,
    state: State<'_, BrowserState>,
    tab_id: String,
) -> Result<TabSnapshot, String> {
    let mut span = state.infrastructure().diagnostics().span("tabs.switch");
    let mut wait = state
        .infrastructure()
        .diagnostics()
        .span("tabs.switch.wait");
    let _operation = state.session().operation().await;
    wait.finish(true, 0);
    drop(wait);
    let mut execution = state
        .infrastructure()
        .diagnostics()
        .span("tabs.switch.execute");
    let result = switch_tab_inner(&app, &state, tab_id);
    execution.finish(result.is_ok(), 0);
    span.finish(result.is_ok(), 0);
    result
}

pub(in crate::state::session_ops) fn switch_tab_inner(
    app: &AppHandle,
    state: &BrowserState,
    tab_id: String,
) -> Result<TabSnapshot, String> {
    let window_id = state.window_of_tab(&tab_id)?;
    let previous_active_id = state
        .session()
        .window(&window_id)
        .ok_or("windows.not_found")?
        .edit_active_tab_id()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let previous_bounds = if crate::window::fullscreen::all(app).is_empty() {
        crate::window::viewport::content_bounds(app, state).ok()
    } else {
        None
    };
    if previous_active_id != tab_id {
        super::links::clear_opener_chain(&previous_active_id);
        if let Some(label) = crate::window::fullscreen::active_in(app, &window_id) {
            crate::window::fullscreen::exit(app, &label, true);
        }
    }
    let activation = (previous_active_id != tab_id).then_some((tab_id.as_str(), false));
    let active_url = TabCheckpoint::commit_with_activation(state, activation, || {
        let selected = state.select_tab(&tab_id)?;
        Ok(selected.url)
    })?;
    reconcile_committed_with_bounds(app, state, previous_bounds.as_deref());

    let snapshot = crate::state::publish::publish_tabs(app, state, &window_id);
    let stats = state.snapshot_privacy_stats();
    crate::security::emit_shell_all(app, "privacy-stats-updated", &stats);
    if !active_url.is_empty() {
        crate::error_log::ignored(crate::security::emit_shell_to(
            app,
            &window_id,
            "content-url-changed",
            &active_url,
        ));
    }

    Ok(snapshot)
}

#[tauri::command]
pub async fn close_tab(
    app: AppHandle,
    state: State<'_, BrowserState>,
    tab_id: String,
    search_engine: Option<String>,
    focus_content: Option<bool>,
) -> Result<TabSnapshot, String> {
    let _operation = state.session().operation().await;
    let window_id = state.window_of_tab(&tab_id).unwrap_or_default();
    let restore_focus = focus_content.unwrap_or(false)
        && state
            .window_of_tab(&tab_id)
            .ok()
            .and_then(|window| state.session().window(&window))
            .is_some_and(|window| {
                window
                    .edit_active_tab_id()
                    .lock()
                    .is_ok_and(|id| *id == tab_id)
            });
    let closing_host = state.session().tabs().lock().ok().and_then(|tabs| {
        tabs.iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| crate::privacy::site_protections::normalize_site_host(&t.url))
    });
    let snapshot = crate::state::session_ops::closed_tabs::close_one(
        &app,
        &state,
        &tab_id,
        search_engine.as_deref(),
    )?;
    if let Some(host) = closing_host {
        let still_open = snapshot.tabs.iter().any(|t| {
            crate::privacy::site_protections::normalize_site_host(&t.url).as_deref()
                == Some(host.as_str())
        });
        let forget = !still_open
            && state
                .policies()
                .site_protections()
                .lock()
                .ok()
                .is_some_and(|map| map.should_forget(&host));
        if forget {
            crate::privacy::forget_site::clear_site_data(&app, &host);
        }
    }
    if restore_focus {
        crate::window::webview_manager::focus_active_content_webview(&app, &window_id)?;
    }
    Ok(snapshot)
}
