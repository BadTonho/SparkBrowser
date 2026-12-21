use crate::state::browser_state::{BrowserState, TabBarBounds, ViewportBounds};
use crate::window::viewport::resize_visible_webviews;
use crate::window::webview_manager::{
    active_content_webview_in, go_back_content_webview, go_forward_content_webview,
    navigate_window_with_search_engine,
};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn focus_address_bar(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    app.get_webview(&super::access::caller_window(&webview))
        .ok_or("Browser shell unavailable")?
        .set_focus()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn navigate_to(
    app: AppHandle,
    webview: tauri::Webview,
    input: String,
    search_engine: Option<String>,
) -> Result<String, String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    navigate_window_with_search_engine(
        &app,
        &super::access::caller_window(&webview),
        &input,
        search_engine.as_deref().unwrap_or("google"),
    )
}

#[tauri::command]
pub async fn go_back(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    go_back_content_webview(&app, &super::access::caller_window(&webview))
}

#[tauri::command]
pub async fn go_forward(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    go_forward_content_webview(&app, &super::access::caller_window(&webview))
}

#[tauri::command]
pub async fn reload_page(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    active_content_webview_in(&app, &super::access::caller_window(&webview))
        .ok_or("Active WebView was not found")?
        // The engine's own reload: a script would need a living page, and after a crash there is none.
        .reload()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_viewport_bounds(
    app: AppHandle,
    webview: tauri::Webview,
    state: State<'_, BrowserState>,
    bounds: ViewportBounds,
    split_ratio: Option<f64>,
    split_key: Option<String>,
    tab_bar: Option<TabBarBounds>,
) -> Result<(), String> {
    if ![
        bounds.x,
        bounds.y,
        bounds.width,
        bounds.height,
        bounds.right_inset,
    ]
    .iter()
    .all(|v| v.is_finite())
        || bounds.width < 100.0
        || bounds.height < 100.0
        || bounds.right_inset < 0.0
    {
        return Err("Invalid viewport bounds".into());
    }
    let ratio_changed = match (split_ratio, split_key) {
        (Some(ratio), Some(key)) => state.preview_split_ratio(&key, ratio).is_ok(),
        _ => false,
    };
    let window_id = super::access::caller_window(&webview);
    let valid_tab_bar = tab_bar.filter(|bar| {
        [bar.x, bar.y, bar.width, bar.height]
            .iter()
            .all(|v| v.is_finite())
            && bar.width >= 16.0
            && bar.height >= 16.0
    });
    state.surfaces().set_tab_bar(&window_id, valid_tab_bar);
    if !state.surfaces().set_viewport(&window_id, bounds)? && !ratio_changed {
        return Ok(());
    }
    let mut span = state.infrastructure().diagnostics().span("viewport.resize");
    let result = resize_visible_webviews(&app, &state);
    span.finish(result.is_ok(), 0);
    result
}
