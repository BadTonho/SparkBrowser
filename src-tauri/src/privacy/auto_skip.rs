use crate::state::browser_state::BrowserState;
use tauri::{AppHandle, Manager};

/// The script, with the YouTube part of the shield rules in use when the web view is created.
pub fn initializer(token: &str) -> String {
    include_str!("auto_skip.js")
        .replace(
            "__AUTO_SKIP_TOKEN__",
            &serde_json::to_string(token).expect("token serializable"),
        )
        .replace(
            "__AUTO_SKIP_RULES__",
            &serde_json::to_string(&super::shield_rules::current().youtube)
                .expect("shield rules are serializable"),
        )
}

/// The saved preference survives a shield pause. Check the document's own host
/// at evaluation time, even if the tab navigated while the update was queued.
pub(crate) fn policy_script(
    token: &str,
    preference: bool,
    shield: bool,
    exceptions: &[String],
) -> Result<String, String> {
    let enabled = preference && shield;
    // Only these two hosts can run the controller. Keep unrelated exceptions out of the update.
    let sites: Vec<_> = exceptions
        .iter()
        .filter(|domain| {
            let host = "www.youtube.com";
            host == domain.as_str()
                || host
                    .strip_suffix(domain.as_str())
                    .is_some_and(|part| part.ends_with('.'))
        })
        .collect();
    Ok(format!(
        "window.__sparkSetAutoSkip?.({}, {enabled}, {});",
        serde_json::to_string(token).map_err(|e| e.to_string())?,
        serde_json::to_string(&sites).map_err(|e| e.to_string())?
    ))
}

fn apply_view(view: &tauri::Webview, token: &str, enabled: bool) -> Result<(), String> {
    let state = view.state::<BrowserState>();
    let shield = *state
        .policies()
        .shield_enabled()
        .lock()
        .map_err(|e| e.to_string())?;
    let exceptions = super::adblock_engine::effective_shield_exceptions(&state);
    view.eval(policy_script(token, enabled, shield, &exceptions)?)
        .map_err(|e| e.to_string())
}

pub fn apply(app: &AppHandle, enabled: bool) -> Result<(), String> {
    if enabled {
        ensure_watcher(app);
    }
    let tokens = app
        .state::<BrowserState>()
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    for (label, token) in tokens {
        if let Some(view) = app.get_webview(&label) {
            apply_view(&view, &token, enabled)?;
        }
    }
    Ok(())
}

pub fn loaded(view: &tauri::Webview, state: &BrowserState, token: &str) {
    let active = state.policies().auto_skip_ads_enabled();
    if active {
        ensure_watcher(view.app_handle());
    }
    crate::error_log::ignored(apply_view(view, token, active));
}

#[cfg(not(windows))]
fn ensure_watcher(_app: &AppHandle) {}

#[cfg(windows)]
fn watcher_notify() -> &'static tokio::sync::Notify {
    static NOTIFY: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();
    NOTIFY.get_or_init(tokio::sync::Notify::new)
}

#[cfg(windows)]
fn ensure_watcher(app: &AppHandle) {
    use std::sync::OnceLock;
    static WATCHER: OnceLock<()> = OnceLock::new();
    let app = app.clone();
    WATCHER.get_or_init(|| {
        tauri::async_runtime::spawn(async move {
            let notify = watcher_notify();
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(700));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                let enabled = app
                    .try_state::<BrowserState>()
                    .is_some_and(|state| state.policies().auto_skip_ads_enabled());
                if !enabled {
                    notify.notified().await;
                    tick.reset();
                    continue;
                }
                tick.tick().await;
                let Some(state) = app.try_state::<BrowserState>() else {
                    continue;
                };
                if !state.policies().auto_skip_ads_enabled() {
                    continue;
                }
                let targets = youtube_watch_targets(&state);
                for (label, token) in targets {
                    windows_click::try_trusted_click(&app, &label, &token).await;
                }
            }
        });
    });
    watcher_notify().notify_one();
}

#[cfg(windows)]
fn youtube_watch_targets(state: &BrowserState) -> Vec<(String, String)> {
    if !state.policies().shield_enabled().lock().is_ok_and(|on| *on) {
        return Vec::new();
    }
    let Ok(tabs) = state.session().tabs().lock() else {
        return Vec::new();
    };
    let matching_labels: Vec<_> = tabs
        .iter()
        .filter(|tab| !tab.is_hibernated && is_youtube_watch(&tab.url))
        .map(|tab| {
            (
                crate::state::tab_model::webview_label_for_tab(&tab.id),
                tab.url.clone(),
            )
        })
        .collect();
    drop(tabs);
    if matching_labels.is_empty() {
        return Vec::new();
    }
    let allowed: Vec<_> = matching_labels
        .into_iter()
        .filter(|(_, url)| super::adblock_engine::site_is_protected(state, url))
        .map(|(label, _)| label)
        .collect();
    let Ok(tokens) = state.security().keyboard_bridge_tokens().lock() else {
        return Vec::new();
    };
    allowed
        .into_iter()
        .filter_map(|label| tokens.get(&label).cloned().map(|token| (label, token)))
        .collect()
}

#[cfg(windows)]
fn is_youtube_watch(raw: &str) -> bool {
    if !raw.starts_with("https://") || !raw.contains("youtube.com/watch") {
        return false;
    }
    let Ok(url) = tauri::Url::parse(raw) else {
        return false;
    };
    url.scheme() == "https"
        && matches!(url.host_str(), Some("youtube.com" | "www.youtube.com"))
        && url.path() == "/watch"
}

#[cfg(windows)]
mod windows_click {
    use crate::isolate::PlatformAccess as _;
    use std::time::Duration;
    use tauri::{AppHandle, Manager};
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
    use windows_core::PCWSTR;

    fn call_cdp(
        core: &ICoreWebView2,
        method: &str,
        params: &serde_json::Value,
        done: Box<dyn FnOnce(Result<String, String>) + 'static>,
    ) {
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, result| {
                done(
                    status
                        .map(|()| result.to_string())
                        .map_err(|error| error.to_string()),
                );
                Ok(())
            })),
        );
        let method_w: Vec<u16> = method.encode_utf16().chain(Some(0)).collect();
        let params_w: Vec<u16> = params.to_string().encode_utf16().chain(Some(0)).collect();
        crate::error_log::ignored(unsafe {
            core.CallDevToolsProtocolMethod(
                PCWSTR(method_w.as_ptr()),
                PCWSTR(params_w.as_ptr()),
                &handler,
            )
        });
    }

    /// Asks the page controller for a visible YouTube skip button and dispatches a native
    /// `isTrusted: true` click via WebView2 DevTools Protocol without moving the user's cursor.
    pub(super) async fn try_trusted_click(app: &AppHandle, label: &str, token: &str) {
        let Some(view) = app.get_webview(label) else {
            return;
        };
        let Ok(encoded_token) = serde_json::to_string(token) else {
            return;
        };
        let expression = format!("window.__sparkAutoSkipTarget?.({encoded_token}) ?? null");
        let (tx, rx) = tokio::sync::oneshot::channel::<Option<(f64, f64)>>();
        let tx = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
        let tx_eval = tx.clone();
        let scheduled = view.with_webview_isolated(move |platform| {
            let Ok(core) = (unsafe { platform.controller().CoreWebView2() }) else {
                if let Ok(mut slot) = tx_eval.lock() {
                    if let Some(tx) = slot.take() {
                        crate::error_log::ignored(tx.send(None));
                    }
                }
                return;
            };
            let params = serde_json::json!({
                "expression": expression,
                "returnByValue": true,
                "allowUnsafeEvalBlockedByCSP": false,
            });
            call_cdp(
                &core,
                "Runtime.evaluate",
                &params,
                Box::new(move |result| {
                    let point = result.ok().and_then(|raw| {
                        let json: serde_json::Value = serde_json::from_str(&raw).ok()?;
                        let value = &json["result"]["value"];
                        let x = value["x"].as_f64()?;
                        let y = value["y"].as_f64()?;
                        (x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0).then_some((x, y))
                    });
                    if let Ok(mut slot) = tx_eval.lock() {
                        if let Some(tx) = slot.take() {
                            crate::error_log::ignored(tx.send(point));
                        }
                    }
                }),
            );
        });
        if scheduled.is_err() {
            return;
        }
        let Ok(Ok(Some((x, y)))) = tokio::time::timeout(Duration::from_secs(2), rx).await else {
            return;
        };
        // The site can be paused while WebView2 is locating the button.
        let state = app.state::<crate::state::browser_state::BrowserState>();
        if !state.policies().auto_skip_ads_enabled()
            || !super::youtube_watch_targets(&state)
                .iter()
                .any(|(id, key)| id == label && key == token)
        {
            return;
        }
        let Some(view) = app.get_webview(label) else {
            return;
        };
        crate::error_log::ignored(view.with_webview_isolated(move |platform| {
            let Ok(core) = (unsafe { platform.controller().CoreWebView2() }) else {
                return;
            };
            let press = serde_json::json!({
                "type": "mousePressed",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1,
            });
            let release = serde_json::json!({
                "type": "mouseReleased",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1,
            });
            let core_release = core.clone();
            call_cdp(
                &core,
                "Input.dispatchMouseEvent",
                &press,
                Box::new(move |result| {
                    if result.is_ok() {
                        call_cdp(
                            &core_release,
                            "Input.dispatchMouseEvent",
                            &release,
                            Box::new(|_| {}),
                        );
                    }
                }),
            );
        }));
    }
}
