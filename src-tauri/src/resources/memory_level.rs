//! Memory level and background suspension of tabs and panels the user is not looking at.
//!
//! Hidden tabs and hidden web app panels are asked to use as little memory as they can while in
//! the background. On Windows:
//! - WebView2's "memory usage target level" (`Low` / `Normal`) trims caches immediately when a
//!   tab or web app panel is hidden, without reloading or breaking live connections.
//! - Hidden, idle, non-exempt tabs are also suspended after a grace period via
//!   `ICoreWebView2_3::TrySuspend` and resumed instantaneously via `Resume()` when shown again,
//!   without reloading or losing form/scroll state.
//!
//! Linux WebKitGTK has no equivalent APIs, so these functions are no-ops there.
#[cfg(windows)]
use crate::isolate::PlatformAccess as _;
#[cfg(windows)]
use crate::sync::Mutex;
#[cfg(windows)]
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::OnceLock;
#[cfg(windows)]
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How long a hidden tab stays idle before `TrySuspend` freezes its background timers and memory.
#[cfg(windows)]
const SUSPEND_AFTER: Duration = Duration::from_secs(45);
/// Faster idle suspension delay while the Ultra Performance level is active.
#[cfg(windows)]
const SUSPEND_AFTER_ULTRA: Duration = Duration::from_secs(8);

static ULTRA_MODE: AtomicBool = AtomicBool::new(false);

/// True while the Ultra Performance level is active.
pub fn is_ultra_mode() -> bool {
    ULTRA_MODE.load(Ordering::Acquire)
}

/// Switches Ultra Performance memory behavior on or off. Enabling it immediately schedules
/// fast suspension for every currently hidden tab, persists startup flags for the next launch,
/// and updates Linux WebKitGTK memory pressure settings.
pub fn set_ultra_mode(app: &AppHandle, ultra: bool) {
    ULTRA_MODE.store(ultra, Ordering::Release);
    if let Ok(dir) = app.path().app_data_dir() {
        tauri::async_runtime::spawn_blocking(move || {
            crate::error_log::ignored(super::engine_flags::save(&dir, ultra));
        });
    }
    super::webkit_memory::apply_to_app(app, ultra);
    #[cfg(windows)]
    if ultra {
        if let Some(state) = app.try_state::<crate::state::browser_state::BrowserState>() {
            let hidden_ids: Vec<String> = state
                .session()
                .tabs()
                .lock()
                .ok()
                .map(|tabs| {
                    tabs.iter()
                        .filter(|tab| !tab.is_active && !tab.is_visible && !tab.is_hibernated)
                        .map(|tab| tab.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            for tab_id in hidden_ids {
                schedule_suspend_tab(app, &tab_id);
            }
        }
        trim_idle_working_sets();
    }
}

/// Throttled working-set trim for idle/suspended WebView2 processes on Windows.
pub fn trim_idle_working_sets() {
    #[cfg(windows)]
    {
        use std::time::Instant;
        const MIN_TRIM_INTERVAL: Duration = Duration::from_secs(15);
        static LAST_TRIM: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
        let gate = LAST_TRIM.get_or_init(|| Mutex::new(None));
        if let Ok(mut last) = gate.lock() {
            if last.is_some_and(|at| at.elapsed() < MIN_TRIM_INTERVAL) {
                return;
            }
            *last = Some(Instant::now());
        }
        tauri::async_runtime::spawn_blocking(super::windows::trim_working_sets);
    }
}

/// Schedules a short-debounced working-set trim when a browser window is minimized on Windows.
/// Only trims if every browser window is still minimized after the debounce.
pub fn on_window_minimized(app: &AppHandle) {
    #[cfg(windows)]
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let all_minimized = app
                .windows()
                .into_iter()
                .filter(|(label, _)| crate::state::tab_model::is_window_label(label))
                .all(|(_, window)| window.is_minimized().unwrap_or(false));
            if all_minimized {
                trim_idle_working_sets();
            }
        });
    }
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(windows)]
fn last_levels() -> &'static Mutex<HashMap<String, bool>> {
    static LEVELS: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    LEVELS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(windows)]
fn suspend_generations() -> &'static Mutex<HashMap<String, u64>> {
    static GENERATIONS: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    GENERATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(windows)]
fn suspended_tabs() -> &'static Mutex<HashSet<String>> {
    static SUSPENDED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SUSPENDED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Drops cached memory-level and suspension tracking when a web view is closed so a future view
/// with the same label always starts fresh.
pub fn forget(label: &str) {
    #[cfg(windows)]
    {
        if let Ok(mut levels) = last_levels().lock() {
            levels.remove(label);
        }
        if let Ok(mut gens) = suspend_generations().lock() {
            gens.remove(label);
        }
        if let Ok(mut suspended) = suspended_tabs().lock() {
            suspended.remove(label);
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

/// True when `host` matches one of the user's hibernation exemptions (exact host or subdomain).
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn host_is_exempt(host: &str, exemptions: &[String]) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    exemptions.iter().any(|entry| {
        let rule = entry.trim().trim_end_matches('.').to_ascii_lowercase();
        !rule.is_empty()
            && (host == rule
                || host
                    .strip_suffix(rule.as_str())
                    .is_some_and(|prefix| prefix.ends_with('.')))
    })
}

#[cfg(windows)]
fn can_suspend_tab(app: &AppHandle, tab_id: &str) -> bool {
    let Some(state) = app.try_state::<crate::state::browser_state::BrowserState>() else {
        return false;
    };
    let tab_info = state.session().tabs().lock().ok().and_then(|tabs| {
        tabs.iter().find(|tab| tab.id == tab_id).map(|tab| {
            (
                tab.is_active,
                tab.is_visible,
                tab.is_hibernated,
                tab.is_pinned,
                tab.activity.document_media,
                tab.url.clone(),
            )
        })
    });
    let Some((is_active, is_visible, is_hibernated, is_pinned, document_media, url)) = tab_info
    else {
        return false;
    };
    if is_active || is_visible || is_hibernated || is_pinned || document_media {
        return false;
    }
    let Ok(parsed) = url::Url::parse(&url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    if let Some(host) = parsed.host_str() {
        let exempt = state
            .session()
            .hibernation_exemptions()
            .lock()
            .is_ok_and(|list| host_is_exempt(host, &list));
        if exempt {
            return false;
        }
    }
    if let Some(media) = app.try_state::<crate::media::MediaService>() {
        if media.tab(tab_id).audible {
            return false;
        }
    }
    true
}

/// Cancels any pending idle suspend for `tab_id` and resumes its WebView2 if it was suspended.
pub fn resume_tab(app: &AppHandle, tab_id: &str) {
    #[cfg(windows)]
    {
        let label = crate::state::tab_model::webview_label_for_tab(tab_id);
        if let Ok(mut gens) = suspend_generations().lock() {
            let entry = gens.entry(label.clone()).or_insert(0);
            *entry = entry.wrapping_add(1);
        }
        let was_suspended = suspended_tabs()
            .lock()
            .is_ok_and(|mut set| set.remove(&label));
        if !was_suspended {
            return;
        }
        let Some(view) = app.get_webview(&label) else {
            return;
        };
        let label_for_log = label.clone();
        crate::error_log::ignored(view.with_webview_isolated(move |platform| {
            use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
            use windows_core::Interface;
            let result = unsafe { platform.controller().CoreWebView2() }
                .and_then(|core| core.cast::<ICoreWebView2_3>())
                .and_then(|core| unsafe { core.Resume() });
            if let Err(error) = result {
                crate::error_log::warn(&format!(
                    "Could not resume suspended webview {label_for_log}: {error}"
                ));
            }
        }));
    }
    #[cfg(not(windows))]
    let _ = (app, tab_id);
}

/// Schedules a delayed `ICoreWebView2_3::TrySuspend` for a hidden tab on Windows.
/// Cancelled automatically if the tab becomes visible again before `SUSPEND_AFTER` elapses,
/// and skipped if the tab is pinned, audible/playing, or matches a hibernation exemption.
pub fn schedule_suspend_tab(app: &AppHandle, tab_id: &str) {
    #[cfg(windows)]
    {
        let label = crate::state::tab_model::webview_label_for_tab(tab_id);
        let generation = {
            let Ok(mut gens) = suspend_generations().lock() else {
                return;
            };
            if gens.len() >= 256 {
                gens.clear();
            }
            let entry = gens.entry(label.clone()).or_insert(0);
            *entry = entry.wrapping_add(1);
            *entry
        };
        let delay = if is_ultra_mode() {
            SUSPEND_AFTER_ULTRA
        } else {
            SUSPEND_AFTER
        };
        let app = app.clone();
        let tab_id = tab_id.to_string();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(delay).await;
            let still_current = suspend_generations()
                .lock()
                .is_ok_and(|gens| gens.get(&label) == Some(&generation));
            if !still_current || !can_suspend_tab(&app, &tab_id) {
                return;
            }
            let Some(view) = app.get_webview(&label) else {
                forget(&label);
                return;
            };
            let label_done = label.clone();
            let label_err = label.clone();
            crate::error_log::ignored(view.with_webview_isolated(move |platform| {
                use webview2_com::{
                    Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler,
                };
                use windows_core::Interface;
                let handler = TrySuspendCompletedHandler::create(crate::isolate::com::completed(
                    Box::new(move |status, succeeded| {
                        if status.is_ok() && succeeded {
                            let still_pending = suspend_generations()
                                .lock()
                                .is_ok_and(|gens| gens.get(&label_done) == Some(&generation));
                            if still_pending {
                                if let Ok(mut set) = suspended_tabs().lock() {
                                    set.insert(label_done.clone());
                                }
                                trim_idle_working_sets();
                            }
                        }
                        Ok(())
                    }),
                ));
                let result = unsafe { platform.controller().CoreWebView2() }
                    .and_then(|core| core.cast::<ICoreWebView2_3>())
                    .and_then(|core| unsafe { core.TrySuspend(&handler) });
                if let Err(error) = result {
                    crate::error_log::warn(&format!(
                        "Could not suspend idle webview {label_err}: {error}"
                    ));
                }
            }));
        });
    }
    #[cfg(not(windows))]
    let _ = (app, tab_id);
}

#[cfg(test)]
mod tests {
    use super::host_is_exempt;

    #[test]
    fn exemption_matches_exact_host_and_subdomains_case_insensitively() {
        let exemptions = vec!["mail.example.com".to_string(), "discord.com".to_string()];
        assert!(host_is_exempt("mail.example.com", &exemptions));
        assert!(host_is_exempt("APP.DISCORD.COM", &exemptions));
        assert!(!host_is_exempt("notdiscord.com", &exemptions));
        assert!(!host_is_exempt("example.com", &exemptions));
    }
}
