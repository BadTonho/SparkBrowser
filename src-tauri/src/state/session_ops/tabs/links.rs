//! Links and pop-ups that open tabs: from pages, from extensions and in the background.
use super::*;
use std::collections::HashMap;
use std::sync::OnceLock;

fn opener_chains() -> &'static crate::sync::Mutex<HashMap<String, Vec<String>>> {
    static CHAINS: OnceLock<crate::sync::Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    CHAINS.get_or_init(|| crate::sync::Mutex::new(HashMap::new()))
}

/// Inserts a tab opened from `source_tab_id` right after it in Chrome-style order: consecutive
/// links opened from the same tab line up as `source -> link 1 -> link 2 -> link 3`. If the user
/// switched tabs or dragged a previous child away, the chain resets to `source + 1`.
pub(super) fn insert_after_opener(tabs: &mut Vec<TabInfo>, source_tab_id: &str, tab: TabInfo) {
    let Some(source_idx) = tabs.iter().position(|t| t.id == source_tab_id) else {
        tabs.push(tab);
        return;
    };
    let source_window = tabs[source_idx].window_id.clone();
    let source_workspace = tabs[source_idx].workspace_id.clone();
    let mut insert_idx = source_idx + 1;
    let new_id = tab.id.clone();
    if let Ok(mut chains) = opener_chains().lock() {
        let chain = chains.entry(source_tab_id.to_string()).or_default();
        // Walk tabs after `source_idx` in the same window & workspace while they belong to this chain.
        let mut contiguous_end = source_idx;
        let mut surviving = Vec::new();
        for (idx, candidate) in tabs.iter().enumerate().skip(source_idx + 1) {
            if candidate.window_id != source_window || candidate.workspace_id != source_workspace {
                continue;
            }
            if chain.iter().any(|id| id == &candidate.id) {
                contiguous_end = idx;
                surviving.push(candidate.id.clone());
            } else {
                break;
            }
        }
        *chain = surviving;
        chain.push(new_id);
        insert_idx = contiguous_end + 1;
    }
    tabs.insert(insert_idx.min(tabs.len()), tab);
}

/// Resets the opener chain for `tab_id` (called when switching away so returning later opens
/// fresh links directly next to it again).
pub(super) fn clear_opener_chain(tab_id: &str) {
    if let Ok(mut chains) = opener_chains().lock() {
        chains.remove(tab_id);
    }
}

pub fn popup_target_allowed(enabled: bool, url: &tauri::Url) -> bool {
    let web = enabled
        && matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none();
    // Pages of installed extensions that are turned on open like web pages, as in Chrome.
    web || (enabled && crate::extensions::pages::is_extension_page(url))
}

/// Opens a page of an installed extension (such as its options) as a new tab of `window_id`.
pub(crate) async fn open_tab_in_active_window(app: &AppHandle, url: String) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let window_id = state
        .snapshot_tabs()
        .into_iter()
        .find(|t| t.is_active)
        .map(|t| t.window_id)
        .unwrap_or_else(|| crate::state::tab_model::MAIN_WINDOW_ID.to_string());
    create_tab_inner(app, &state, Some(url), None, None, &window_id).map(|_| ())
}

pub async fn open_extension_page(
    app: &AppHandle,
    window_id: &str,
    url: tauri::Url,
) -> Result<(), String> {
    if !crate::extensions::pages::is_extension_page(&url) {
        return Err("Not a page of an extension that is turned on".into());
    }
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    create_tab_inner(app, &state, Some(url.to_string()), None, None, window_id).map(|_| ())
}

/// Opens a web page that an extension's own interface (its popup) asks for as a new tab of browser
/// window `window_id`, as Chrome does.
pub fn open_extension_link(app: AppHandle, window_id: String, url: tauri::Url) {
    if !popup_target_allowed(true, &url) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app.state::<BrowserState>();
        let _operation = state.session().operation().await;
        if let Err(error) =
            create_tab_inner(&app, &state, Some(url.to_string()), None, None, &window_id)
        {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "A link from an extension popup could not open as a tab",
                &error,
            );
        }
    });
}

/// Opens an authenticated user-selected link without activating the new tab.
pub fn open_user_link(app: AppHandle, source_tab: String, generation: String, url: tauri::Url) {
    if !popup_target_allowed(true, &url) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app.state::<BrowserState>();
        let _operation = state.session().operation().await;
        let label = crate::state::tab_model::webview_label_for_tab(&source_tab);
        if !crate::window::navigation_state::is_current_generation(&app, &label, &generation) {
            return;
        }
        let source = state
            .session()
            .edit_tabs()
            .lock()
            .ok()
            .and_then(|tabs| tabs.iter().find(|tab| tab.id == source_tab).cloned());
        let Some(source) = source else {
            return;
        };
        let shield = state
            .policies()
            .shield_enabled()
            .lock()
            .map(|v| *v)
            .unwrap_or(true);
        if crate::privacy::adblock_engine::site_is_protected(&state, url.as_str())
            && crate::privacy::adblock_engine::should_block_url(url.as_str(), shield)
        {
            return;
        }
        let id = match state.session().edit_next_tab_counter().lock() {
            Ok(mut next) => {
                let id = format!("tab-{}", *next);
                *next += 1;
                id
            }
            Err(_) => return,
        };
        let result = TabCheckpoint::commit(&state, || {
            let mut tab = if source.is_ephemeral {
                TabInfo::new_ephemeral(
                    id.clone(),
                    url.to_string(),
                    source.workspace_id.clone(),
                    false,
                )
            } else {
                TabInfo::new(
                    id.clone(),
                    url.to_string(),
                    source.workspace_id.clone(),
                    false,
                )
            };
            if !source.is_ephemeral {
                tab.container_id = source.container_id.clone();
            }
            tab.is_hibernated = true;
            tab.window_id.clone_from(&source.window_id);
            let mut tabs = state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?;
            insert_after_opener(&mut tabs, &source_tab, tab);
            Ok(())
        });
        if result.is_ok() {
            reconcile_committed(&app, &state);
            crate::state::publish::publish_tabs(&app, &state, &source.window_id);
        }
    });
}

/// Opens an address beside `source_tab` without switching to it and loads it (the new tab's
/// background music). Returns the new tab's id. The page is checked by the privacy shield first.
pub(crate) async fn open_background_tab(
    app: &AppHandle,
    source_tab: &str,
    url: &tauri::Url,
) -> Result<String, String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("invalid_link".into());
    }
    let state = app.state::<BrowserState>();
    let id = {
        let _operation = state.session().operation().await;
        let source = state
            .session()
            .edit_tabs()
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .find(|tab| tab.id == source_tab)
            .cloned()
            .ok_or("Tab not found")?;
        let shield = state
            .policies()
            .shield_enabled()
            .lock()
            .map(|v| *v)
            .unwrap_or(true);
        if crate::privacy::adblock_engine::site_is_protected(&state, url.as_str())
            && crate::privacy::adblock_engine::should_block_url(url.as_str(), shield)
        {
            return Err("Navigation blocked by the privacy shield".into());
        }
        let id = {
            let mut next = state
                .session()
                .edit_next_tab_counter()
                .lock()
                .map_err(|e| e.to_string())?;
            let id = format!("tab-{}", *next);
            *next += 1;
            id
        };
        TabCheckpoint::commit(&state, || {
            let mut tab = TabInfo::new(
                id.clone(),
                url.to_string(),
                source.workspace_id.clone(),
                false,
            );
            tab.container_id = source.container_id.clone();
            // Created asleep and woken below, so it loads without ever becoming the active tab.
            tab.is_hibernated = true;
            tab.window_id.clone_from(&source.window_id);
            let mut tabs = state
                .session()
                .edit_tabs()
                .lock()
                .map_err(|e| e.to_string())?;
            insert_after_opener(&mut tabs, source_tab, tab);
            Ok(())
        })?;
        reconcile_committed(app, &state);
        crate::state::publish::publish_tabs(app, &state, &source.window_id);
        id
    };
    wake_tab(app, &id).await?;
    Ok(id)
}

/// Normal new-tab links (`<a target="_blank">`, with no explicit popup size or position) open as
/// tabs while still respecting the ad/tracker shield; sized/positioned pop-up windows also require
/// the `allow_popups` setting. Internal PiP windows are handled separately.
pub fn open_popup_url(
    app: AppHandle,
    source_tab: String,
    generation: String,
    url: tauri::Url,
    is_popup_window: bool,
) {
    let allowed = !is_popup_window || app.state::<BrowserState>().policies().allow_popups();
    if !popup_target_allowed(allowed, &url) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app.state::<BrowserState>();
        let _operation = state.session().operation().await;
        let label = crate::state::tab_model::webview_label_for_tab(&source_tab);
        if !crate::window::navigation_state::is_current_generation(&app, &label, &generation) {
            return;
        }
        let allowed = !is_popup_window || state.policies().allow_popups();
        if !popup_target_allowed(allowed, &url) {
            return;
        }
        let shield = state
            .policies()
            .shield_enabled()
            .lock()
            .map(|v| *v)
            .unwrap_or(true);
        if crate::privacy::adblock_engine::site_is_protected(&state, url.as_str())
            && crate::privacy::adblock_engine::should_block_url(url.as_str(), shield)
        {
            return;
        }
        let source = state
            .session()
            .edit_tabs()
            .lock()
            .ok()
            .and_then(|tabs| tabs.iter().find(|tab| tab.id == source_tab).cloned());
        if let Some(source) = source {
            // A fresh ephemeral profile installs the extension again. If its install handler
            // reopens the page assigned to this tab, creating another profile repeats the cycle.
            if source.is_ephemeral
                && url.scheme() == "chrome-extension"
                && source.url == url.as_str()
            {
                crate::error_log::report(
                    crate::error_log::Level::Info,
                    "extensions",
                    "Suppressed an extension page reopening itself in an ephemeral tab",
                    &format!("Source tab: {}", source.id),
                );
                return;
            }
            crate::error_log::ignored(create_tab_inner_ext(
                &app,
                &state,
                Some(url.to_string()),
                None,
                None,
                TabProfile {
                    is_ephemeral: source.is_ephemeral,
                    container_id: source.container_id,
                    workspace_id: Some(source.workspace_id),
                    window_id: Some(source.window_id),
                    opener_tab_id: Some(source.id),
                },
            ));
        }
    });
}

#[cfg(test)]
mod popup_tests {
    use super::*;

    #[test]
    fn popup_policy_allows_only_credential_free_web_urls_when_enabled() {
        for value in ["https://example.test/path", "http://example.test/"] {
            assert!(popup_target_allowed(true, &value.parse().unwrap()));
        }
        for value in [
            "about:blank",
            "javascript:alert(1)",
            "file:///tmp/file",
            "https://user:pass@example.test/",
        ] {
            assert!(!popup_target_allowed(true, &value.parse().unwrap()));
        }
        assert!(!popup_target_allowed(
            false,
            &"https://example.test/".parse().unwrap()
        ));
    }

    fn make_tab(id: &str, ws: &str) -> TabInfo {
        let mut t = TabInfo::new(id.into(), "https://example.test/".into(), ws.into(), false);
        t.window_id = crate::state::tab_model::MAIN_WINDOW_ID.into();
        t
    }

    #[test]
    fn consecutive_links_insert_in_chrome_order_after_opener_and_reset_on_switch() {
        let mut tabs = vec![make_tab("a", "ws1"), make_tab("z", "ws1")];
        clear_opener_chain("a");

        insert_after_opener(&mut tabs, "a", make_tab("link-1", "ws1"));
        insert_after_opener(&mut tabs, "a", make_tab("link-2", "ws1"));
        insert_after_opener(&mut tabs, "a", make_tab("link-3", "ws1"));
        let ids: Vec<&str> = tabs.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "link-1", "link-2", "link-3", "z"]);

        // Closing link-2 keeps link-3 contiguous, so link-4 opens after link-3.
        tabs.retain(|t| t.id != "link-2");
        insert_after_opener(&mut tabs, "a", make_tab("link-4", "ws1"));
        let ids: Vec<&str> = tabs.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "link-1", "link-3", "link-4", "z"]);

        // Switching away resets the chain, so a later link opens directly next to `a`.
        clear_opener_chain("a");
        insert_after_opener(&mut tabs, "a", make_tab("fresh", "ws1"));
        let ids: Vec<&str> = tabs.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "fresh", "link-1", "link-3", "link-4", "z"]);
        clear_opener_chain("a");
    }
}
