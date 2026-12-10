//! Memory level of the tabs and panels the user is not looking at.
//!
//! Hidden tabs and hidden web app panels are asked to use as little memory as they can while in
//! the background. On Windows this is WebView2's "memory usage target level" (`Low` trims what a
//! hidden page can give back without reloading or breaking live connections; `Normal` is restored
//! when shown). The engine has no such control on Linux, so there it is a no-op.
#[cfg(windows)]
use crate::isolate::PlatformAccess as _;
#[cfg(windows)]
use crate::sync::Mutex;
#[cfg(windows)]
use std::collections::HashMap;
#[cfg(windows)]
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
fn last_levels() -> &'static Mutex<HashMap<String, bool>> {
    static LEVELS: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    LEVELS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Drops the cached target level when a web view is closed so a future view with the same label
/// always applies its initial level.
pub fn forget(label: &str) {
    #[cfg(windows)]
    {
        if let Ok(mut levels) = last_levels().lock() {
            levels.remove(label);
        }
    }
    #[cfg(not(windows))]
    let _ = label;
}

/// Asks the engine to keep `view` at the low (`true`) or normal (`false`) memory level.
/// Deduplicates repeated calls with the same level so resize/layout ticks stay zero-cost.
pub fn set_webview_level(view: &tauri::Webview, low: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let label = view.label().to_string();
        if let Ok(mut levels) = last_levels().lock() {
            if levels.get(&label) == Some(&low) {
                return Ok(());
            }
            if levels.len() >= 256 {
                levels.clear();
            }
            levels.insert(label.clone(), low);
        }
        view.with_webview_isolated(move |platform| {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            };
            use windows_core::Interface;
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let result = unsafe { platform.controller().CoreWebView2() }
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| unsafe { core.SetMemoryUsageTargetLevel(level) });
            if let Err(error) = result {
                crate::error_log::warn(&format!(
                    "Could not set the memory level of webview {label}: {error}"
                ));
            }
        })
        .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (view, low);
        Ok(())
    }
}

/// Asks the engine to keep the tab's page at the low (`true`) or the normal (`false`) memory level.
/// A tab without a page (a hibernated one) has nothing to change.
pub fn set_tab_level(app: &AppHandle, tab_id: &str, low: bool) -> Result<(), String> {
    let label = crate::state::tab_model::webview_label_for_tab(tab_id);
    let Some(view) = app.get_webview(&label) else {
        forget(&label);
        return Ok(());
    };
    set_webview_level(&view, low)
}
