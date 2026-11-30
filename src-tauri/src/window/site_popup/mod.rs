//! A login popup must belong to the opener's browsing context for redirects, postMessage and close.
use crate::{commands::tabs::popup_target_allowed, state::browser_state::BrowserState};
use tauri::{
    webview::{NewWindowFeatures, NewWindowResponse},
    AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::install;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::install;

fn allowed(app: &AppHandle, url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    let state = app.state::<BrowserState>();
    let shield = state
        .policies()
        .shield_enabled()
        .lock()
        .map(|on| *on)
        .unwrap_or(true);
    popup_target_allowed(true, url)
        && url.host_str() != Some("tauri.localhost")
        && url.origin() != crate::security::documents::asset_base(app).origin()
        && !(state.policies().https_only().enabled()
            && url.scheme() == "http"
            && !crate::privacy::https_only::is_exempt(url))
        && !(crate::privacy::adblock_engine::site_is_protected(&state, url.as_str())
            && crate::privacy::adblock_engine::should_block_url(url.as_str(), shield))
}

fn open(
    app: &AppHandle,
    tab: &str,
    token: &str,
    url: Url,
    features: NewWindowFeatures,
    gesture: bool,
    ordinary_link: bool,
) -> Option<WebviewWindow> {
    let label = crate::state::tab_model::webview_label_for_tab(tab);
    if !super::navigation_state::is_current_generation(app, &label, token) {
        return None;
    }
    if url.as_str().starts_with("about:blank#spark-pip-") {
        return match crate::media::pip_window::new_window(app, tab, token, &url, features) {
            NewWindowResponse::Create { window } => Some(window),
            _ => None,
        };
    }
    if !gesture && !app.state::<BrowserState>().policies().allow_popups() {
        return None;
    }
    if ordinary_link && url.as_str() != "about:blank" {
        crate::commands::tabs::open_popup_url(app.clone(), tab.into(), token.into(), url, false);
        return None;
    }
    if !allowed(app, &url) {
        return None;
    }
    let label = format!(
        "site-popup-{}",
        super::webview_manager::create_internal_bridge_token()
    );
    let policy = app.clone();
    // The engine navigates the related view itself, preserving POST bodies and the opener.
    let builder = WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::External("about:blank".parse().unwrap()),
    )
    .inner_size(520.0, 640.0)
    .window_features(features)
    .title(url.host_str().unwrap_or("Spark"))
    .on_page_load(|window, page| {
        crate::isolate::run(|| {
            crate::error_log::ignored(window.set_title(page.url().host_str().unwrap_or("Spark")));
        });
    })
    .on_navigation(crate::isolate::navigation(move |target| {
        allowed(&policy, target)
    }))
    .on_new_window(crate::isolate::new_window(|_, _| NewWindowResponse::Deny));
    #[cfg(windows)]
    let builder = builder.browser_extensions_enabled(true);
    match builder.build() {
        Ok(window) => {
            if let Err(error) = crate::security::harden(app, window.as_ref(), false) {
                crate::error_log::warn(&format!("Could not configure site popup: {error}"));
                crate::error_log::ignored(window.destroy());
                return None;
            }
            Some(window)
        }
        Err(error) => {
            crate::error_log::warn(&format!("Could not create site popup: {error}"));
            None
        }
    }
}
