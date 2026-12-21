//! The page protections of each tab on Windows: the script of the shield and of the fingerprinting
//! protection, which carry the site exceptions.
//!
//! Spark registers that script itself instead of using the web view's initialization scripts, which
//! cannot be taken away again. With its id at hand, a change of protection replaces it, and the open
//! tab gets the new rules by loading its page again, keeping its history.
//!
//! Other platforms add the same two scripts when a tab is created (`content_factory`) and rebuild
//! the pages after a change.
#[cfg(windows)]
use crate::isolate::PlatformAccess as _;
#[cfg(windows)]
use crate::state::browser_state::BrowserState;
#[cfg(windows)]
use tauri::{AppHandle, Manager};
#[cfg(windows)]
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::ICoreWebView2,
};

#[cfg(windows)]
mod frames;

// A frame only needs the shield credential, never the tab's native bridge token.
#[cfg(windows)]
fn shield_key(token: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(format!("spark-shield:{token}")))
}

/// The protections of the documents of the tab that holds `token`, as they are set now.
#[cfg(windows)]
fn page_script(state: &BrowserState, enabled: bool, token: &str) -> Result<String, String> {
    let exceptions = crate::privacy::adblock_engine::effective_shield_exceptions(state);
    let shield = crate::privacy::adblock_engine::build_content_shield_script_with_exceptions(
        enabled,
        &shield_key(token),
        &exceptions,
    );
    let protections = state.policies().site_protections();
    let fingerprinting = crate::privacy::site_protections::build_fingerprint_script(
        enabled,
        &*protections.lock().map_err(|e| e.to_string())?,
    );
    Ok(format!("{shield}\n;\n{fingerprinting}"))
}

/// Registers `script` for the future documents of `core`. `done` gets the id of the registration,
/// or why there is none, once the engine is ready to run it.
#[cfg(windows)]
fn add_script(
    core: &ICoreWebView2,
    script: &str,
    done: impl FnOnce(Result<String, String>) + 'static,
) {
    let done = std::rc::Rc::new(std::cell::RefCell::new(Some(done)));
    let answer = std::rc::Rc::clone(&done);
    let callback = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
        crate::isolate::com::completed(Box::new(move |status, id| {
            let done = answer.borrow_mut().take();
            if let Some(done) = done {
                done(status.map(|()| id).map_err(|e| e.to_string()));
            }
            Ok(())
        })),
    );
    let source = CoTaskMemPWSTR::from(script);
    let requested = unsafe {
        core.AddScriptToExecuteOnDocumentCreated(*source.as_ref().as_pcwstr(), &callback)
    };
    if let Err(error) = requested {
        let done = done.borrow_mut().take();
        if let Some(done) = done {
            done(Err(error.to_string()));
        }
    }
}

/// Gives a new tab its protections and then runs `then`, which starts its first navigation. A
/// failure is reported and does not keep the tab blank. Runs on the interface thread.
#[cfg(windows)]
pub(crate) fn install_then(
    app: &AppHandle,
    core: &ICoreWebView2,
    label: &str,
    token: &str,
    then: impl FnOnce() + 'static,
) {
    let state = app.state::<BrowserState>();
    let enabled = state
        .policies()
        .shield_enabled()
        .lock()
        .map(|enabled| *enabled)
        .unwrap_or(true);
    let script = match page_script(&state, enabled, token) {
        Ok(script) => script,
        Err(error) => {
            report_missing(app, &error);
            return then();
        }
    };
    crate::error_log::ignored(frames::install(core, shield_key(token)));
    let (app, label, token, view) = (
        app.clone(),
        label.to_owned(),
        token.to_owned(),
        core.clone(),
    );
    add_script(core, &script, move |result| {
        match result {
            Ok(id) => keep_first(&app, &view, label, &token, id),
            Err(error) => report_missing(&app, &error),
        }
        then();
    });
}

/// Remembers the registration made when a tab was created.
#[cfg(windows)]
fn keep_first(app: &AppHandle, core: &ICoreWebView2, label: String, token: &str, id: String) {
    let state = app.state::<BrowserState>();
    // The tab may have been closed while the engine was registering the script.
    let current = state
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .is_ok_and(|tokens| tokens.get(&label).is_some_and(|value| value == token));
    if !current {
        return;
    }
    let stale = match state.security().shield_script_ids().lock() {
        Ok(mut ids) => match ids.entry(label) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(id);
                None
            }
            // A change of protection arrived first: its script is the newer one.
            std::collections::hash_map::Entry::Occupied(_) => Some(id),
        },
        Err(_) => None,
    };
    if let Some(stale) = stale {
        let stale = CoTaskMemPWSTR::from(stale.as_str());
        crate::error_log::ignored(unsafe {
            core.RemoveScriptToExecuteOnDocumentCreated(*stale.as_ref().as_pcwstr())
        });
    }
}

#[cfg(windows)]
fn report_missing(app: &AppHandle, error: &str) {
    crate::error_log::warn(&format!(
        "Could not add the page protections to a tab: {error}"
    ));
    crate::error_log::ignored(crate::security::emit_shell(
        app,
        "browser-error",
        "Page protections could not be installed for a tab",
    ));
}

/// Replaces each tab's script with one for the current protections, then updates the shield switch
/// and site exceptions of the live document without navigating it.
#[cfg(windows)]
pub async fn apply_content_policy(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let tokens = state
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let exceptions = crate::privacy::adblock_engine::effective_shield_exceptions(&state);
    let sites = serde_json::to_string(&exceptions).map_err(|e| e.to_string())?;
    for (label, token) in tokens {
        let Some(view) = app.get_webview(&label) else {
            continue;
        };
        let skip = crate::privacy::auto_skip::policy_script(
            &token,
            state.policies().auto_skip_ads_enabled(),
            enabled,
            &exceptions,
        )?;
        let key = shield_key(&token);
        let policy = format!(
            "window.__sparkSetShieldPolicy?.({}, {enabled}, {sites});",
            serde_json::to_string(&key).map_err(|e| e.to_string())?
        );
        let replacement = page_script(&state, enabled, &token)?;
        let old = state
            .security()
            .shield_script_ids()
            .lock()
            .map_err(|e| e.to_string())?
            .get(&label)
            .cloned();
        let (send, receive) = tokio::sync::oneshot::channel();
        view.with_webview_isolated(move |platform| {
            match unsafe { platform.controller().CoreWebView2() } {
                Ok(core) => add_script(&core, &replacement, move |result| {
                    crate::error_log::ignored(send.send(result));
                }),
                Err(error) => crate::error_log::ignored(send.send(Err(error.to_string()))),
            }
        })
        .map_err(|e| e.to_string())?;
        let id = receive.await.map_err(|e| e.to_string())??;
        state
            .security()
            .shield_script_ids()
            .lock()
            .map_err(|e| e.to_string())?
            .insert(label, id);
        if let Some(old) = old {
            let (send, receive) = tokio::sync::oneshot::channel();
            view.with_webview_isolated(move |platform| {
                let old = CoTaskMemPWSTR::from(old.as_str());
                let result = unsafe {
                    platform.controller().CoreWebView2().and_then(|core| {
                        core.RemoveScriptToExecuteOnDocumentCreated(*old.as_ref().as_pcwstr())
                    })
                }
                .map_err(|e| e.to_string());
                crate::error_log::ignored(send.send(result));
            })
            .map_err(|e| e.to_string())?;
            receive.await.map_err(|e| e.to_string())??;
        }
        view.eval(format!("{skip}{policy}"))
            .map_err(|e| e.to_string())?;
        view.with_webview_isolated(move |_| frames::update(&key, &policy))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
