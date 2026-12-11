//! Extensions in WebView2. Each data folder (the default one, isolated workspaces, account
//! containers, private tabs) is its own WebView2 profile with its own list of extensions, so every
//! change is applied to each profile that is open, and a profile is brought in line with the
//! database when one of its tabs is created (see `reconcile`).
use super::Desired;
use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, Webview};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler, CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler,
};
use windows_core::{Interface, BOOL, PCWSTR};

mod popup;
pub use popup::show_popup;

type Reply<T> = Arc<Mutex<Option<tokio::sync::oneshot::Sender<Result<T, String>>>>>;

/// Longest wait for one engine operation. Loading a large extension takes a few seconds.
const ENGINE_TIMEOUT: Duration = Duration::from_secs(30);

fn reply<T>(sender: &Reply<T>, result: Result<T, String>) {
    if let Ok(mut sender) = sender.lock() {
        if let Some(sender) = sender.take() {
            crate::error_log::ignored(sender.send(result).map_err(|_| "the receiver was dropped"));
        }
    }
}

pub fn get_profile7(core: &ICoreWebView2) -> Result<ICoreWebView2Profile7, String> {
    unsafe {
        core.cast::<ICoreWebView2_13>()
            .and_then(|c| c.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile7>())
            .map_err(|e| format!("ICoreWebView2Profile7 unavailable: {}", e))
    }
}

/// Runs `operation` on the profile of `view` on the interface thread and waits for its answer.
async fn with_profile7<T: Send + 'static>(
    view: &Webview,
    operation: impl FnOnce(ICoreWebView2Profile7, Reply<T>) -> Result<(), String> + Send + 'static,
) -> Result<T, String> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let send = Arc::new(Mutex::new(Some(send)));

    view.with_webview_isolated(move |platform| {
        let result = unsafe { platform.controller().CoreWebView2() }
            .map_err(|e| e.to_string())
            .and_then(|core| get_profile7(&core))
            .and_then(|profile| operation(profile, send.clone()));

        if let Err(error) = result {
            reply(&send, Err(error));
        }
    })
    .map_err(|e| e.to_string())?;

    tokio::time::timeout(ENGINE_TIMEOUT, receive)
        .await
        .map_err(|_| format!("The extension engine did not answer in {ENGINE_TIMEOUT:?}"))?
        .map_err(|e| e.to_string())?
}

/// The view whose profile an install goes to first: the active tab, or the shell.
fn active_view(app: &AppHandle) -> Result<Webview, String> {
    crate::window::webview_manager::active_content_webview(app)
        .or_else(|| app.get_webview("main"))
        .ok_or_else(|| "No webview available for extension profile".to_string())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Adds an unpacked browser extension to the active profile. Returns the WebView2 extension id.
pub async fn add_browser_extension(
    app: &AppHandle,
    extension_folder_path: &str,
) -> Result<String, String> {
    add_to(&active_view(app)?, extension_folder_path).await
}

async fn add_to(view: &Webview, path: &str) -> Result<String, String> {
    let wide_path = wide(path);
    with_profile7(view, move |profile, send| {
        let done = send.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, extension| {
                let result = status
                    .map_err(|e| format!("AddBrowserExtension failed: {e}"))
                    .and_then(|()| extension.ok_or("Extension added but handle is null".into()))
                    .and_then(|extension| {
                        let mut raw_id = Default::default();
                        unsafe { extension.Id(&mut raw_id) }
                            .map_err(|e| format!("Failed to retrieve extension ID: {e}"))?;
                        Ok(CoTaskMemPWSTR::from(raw_id).to_string())
                    });
                reply(&done, result);
                Ok(())
            })),
        );
        unsafe { profile.AddBrowserExtension(PCWSTR(wide_path.as_ptr()), &handler) }
            .map_err(|e| format!("Failed to call AddBrowserExtension: {e}"))
    })
    .await
}

/// The extensions of the profile of `view`, as id → enabled.
async fn installed_in(view: &Webview) -> Result<HashMap<String, bool>, String> {
    with_profile7(view, move |profile, send| {
        let done = send.clone();
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, list| {
                let result = (|| {
                    status.map_err(|e| format!("GetBrowserExtensions failed: {e}"))?;
                    let Some(list) = list else {
                        return Ok(HashMap::new());
                    };
                    let mut count = 0;
                    unsafe { list.Count(&mut count) }
                        .map_err(|e| format!("Failed to count extensions: {e}"))?;
                    let mut found = HashMap::new();
                    for index in 0..count {
                        let item = unsafe { list.GetValueAtIndex(index) }
                            .map_err(|e| format!("Failed to read extension {index}: {e}"))?;
                        let mut raw_id = Default::default();
                        let mut enabled = BOOL::default();
                        unsafe {
                            item.Id(&mut raw_id)
                                .and_then(|()| item.IsEnabled(&mut enabled))
                                .map_err(|e| format!("Failed to read extension {index}: {e}"))?;
                        }
                        found.insert(CoTaskMemPWSTR::from(raw_id).to_string(), enabled.as_bool());
                    }
                    Ok(found)
                })();
                reply(&done, result);
                Ok(())
            })),
        );
        unsafe { profile.GetBrowserExtensions(&handler) }
            .map_err(|e| format!("Failed to call GetBrowserExtensions: {e}"))
    })
    .await
}

enum Change {
    Enable(bool),
    Remove,
}

/// Turns on, turns off or removes extension `id` in the profile of `view`. An extension the profile
/// does not have counts as done.
async fn change_in(view: &Webview, id: String, change: Change) -> Result<(), String> {
    with_profile7(view, move |profile, send| {
        let done = send.clone();
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, list| {
                let found = (|| {
                    status.map_err(|e| format!("GetBrowserExtensions failed: {e}"))?;
                    let Some(list) = list else { return Ok(None) };
                    let mut count = 0;
                    unsafe { list.Count(&mut count) }
                        .map_err(|e| format!("Failed to count extensions: {e}"))?;
                    for index in 0..count {
                        let Ok(item) = (unsafe { list.GetValueAtIndex(index) }) else {
                            continue;
                        };
                        let mut raw_id = Default::default();
                        if unsafe { item.Id(&mut raw_id) }.is_ok()
                            && CoTaskMemPWSTR::from(raw_id).to_string() == id
                        {
                            return Ok(Some(item));
                        }
                    }
                    Ok(None)
                })();
                let extension = match found {
                    Ok(Some(extension)) => extension,
                    Ok(None) => {
                        reply(&done, Ok(()));
                        return Ok(());
                    }
                    Err(error) => {
                        reply(&done, Err(error));
                        return Ok(());
                    }
                };
                let finished = done.clone();
                let answer = Box::new(move |status: windows_core::Result<()>| {
                    reply(&finished, status.map_err(|e| e.to_string()));
                    Ok(())
                });
                let called = unsafe {
                    match change {
                        Change::Enable(enabled) => extension.Enable(
                            enabled,
                            &BrowserExtensionEnableCompletedHandler::create(
                                crate::isolate::com::finished(answer),
                            ),
                        ),
                        Change::Remove => {
                            extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(
                                crate::isolate::com::finished(answer),
                            ))
                        }
                    }
                };
                if let Err(error) = called {
                    reply(&done, Err(format!("Failed to change extension: {error}")));
                }
                Ok(())
            })),
        );
        unsafe { profile.GetBrowserExtensions(&handler) }
            .map_err(|e| format!("Failed to call GetBrowserExtensions: {e}"))
    })
    .await
}

/// What `reconcile` has to do to a profile holding `present` (id → enabled).
#[derive(Debug, PartialEq)]
enum Step {
    Add(usize),
    Enable(String, bool),
    Remove(String),
}

fn plan(desired: &Desired, present: &HashMap<String, bool>) -> Vec<Step> {
    let wanted = &desired.installed;
    let mut steps = Vec::new();
    for (index, extension) in wanted.iter().enumerate() {
        match present.get(&extension.id) {
            None if extension.enabled => steps.push(Step::Add(index)),
            Some(&enabled) if enabled != extension.enabled => {
                steps.push(Step::Enable(extension.id.clone(), extension.enabled))
            }
            _ => {}
        }
    }
    // Only ids Spark retired leave a profile: the engine also lists its built-in extensions.
    steps.extend(
        desired
            .retired
            .iter()
            .filter(|id| present.contains_key(*id))
            .filter(|id| !wanted.iter().any(|extension| &extension.id == *id))
            .cloned()
            .map(Step::Remove),
    );
    steps
}

/// Brings the profile of `view` in line with `wanted`: adds what is missing, turns extensions on or
/// off as recorded and removes the ones that were uninstalled (or replaced under a new id). Every
/// step is tried. The first failure to add or switch an extension is returned; a failed removal is
/// only logged, as it must not block what the person asked for and is tried again later.
pub(super) async fn reconcile(view: &Webview, desired: &Desired) -> Result<(), String> {
    let wanted = &desired.installed;
    let present = installed_in(view).await?;
    let mut first_error = None;
    for step in plan(desired, &present) {
        let removal = matches!(step, Step::Remove(_));
        let (what, result) = match step {
            Step::Add(index) => {
                let extension = &wanted[index];
                let result = add_to(view, &extension.path).await.map(|id| {
                    if id != extension.id {
                        crate::error_log::report(
                            crate::error_log::Level::Warning,
                            "extensions",
                            "An extension got a different id in another profile",
                            &format!("expected {}, got {id}", extension.id),
                        );
                    }
                });
                (format!("add {}", extension.id), result)
            }
            Step::Enable(id, enabled) => (
                format!("turn {} {}", if enabled { "on" } else { "off" }, id),
                change_in(view, id, Change::Enable(enabled)).await,
            ),
            Step::Remove(id) => (
                format!("remove {id}"),
                change_in(view, id, Change::Remove).await,
            ),
        };
        if let Err(error) = result {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                &format!("Could not {what} in the profile of {}", view.label()),
                &error,
            );
            if !removal {
                first_error.get_or_insert(error);
            }
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// One web view per open profile: a tab of each data folder, and the shell for the default folder
/// when no tab of it is open.
fn one_view_per_profile(app: &AppHandle) -> Vec<Webview> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let mut labels = state
        .surfaces()
        .content_profiles()
        .one_label_per_profile()
        .unwrap_or_default();
    if !labels
        .iter()
        .any(|(_, profile)| *profile == crate::window::workspace_data::ContentProfile::Default)
    {
        labels.push((
            "main".into(),
            crate::window::workspace_data::ContentProfile::Default,
        ));
    }
    labels
        .into_iter()
        .filter_map(|(label, _)| app.get_webview(&label))
        .collect()
}

/// Brings every open profile in line with the database.
pub(super) async fn reconcile_all(app: &AppHandle, desired: &Desired) -> Result<(), String> {
    let mut first_error = None;
    for view in one_view_per_profile(app) {
        if let Err(error) = reconcile(&view, desired).await {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Loads the files of updated extension `id` (now in `path`) again in every open profile that has
/// it turned on: adding an extension the profile already holds makes the engine reload it from
/// disk, keeping its data. Profiles without it get it from `reconcile`. Every profile is tried; the
/// first failure is returned after each one is logged.
pub(super) async fn reload_everywhere(app: &AppHandle, path: &str, id: &str) -> Result<(), String> {
    let mut first_error = None;
    for view in one_view_per_profile(app) {
        let result = match installed_in(&view).await {
            Ok(present) if present.get(id) == Some(&true) => add_to(&view, path).await.map(|got| {
                if got != id {
                    crate::error_log::report(
                        crate::error_log::Level::Warning,
                        "extensions",
                        "An updated extension got a different id",
                        &format!("expected {id}, got {got}"),
                    );
                }
            }),
            Ok(_) => Ok(()),
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                &format!(
                    "Could not load the update of {id} in the profile of {}",
                    view.label()
                ),
                &error,
            );
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Brings the profile of a newly created tab in line with the database, in the background: the tab
/// opens at once, and a failure is logged with what failed.
pub fn sync_new_webview(app: &AppHandle, view: &Webview) -> Result<(), String> {
    let (app, view) = (app.clone(), view.clone());
    tauri::async_runtime::spawn(async move {
        let _operation = super::operation_lock().await;
        let result = match super::desired(&app) {
            Ok(desired) if desired.installed.is_empty() && desired.retired.is_empty() => Ok(()),
            Ok(desired) => reconcile(&view, &desired).await,
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                &format!("Extension sync to {} failed", view.label()),
                &error,
            );
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::Wanted;
    use super::*;

    fn wanted(id: &str, enabled: bool) -> Wanted {
        Wanted {
            id: id.into(),
            path: format!("extensions/{id}"),
            enabled,
        }
    }

    #[test]
    fn a_profile_is_brought_in_line_with_the_database() {
        let installed = vec![
            wanted("missing-on", true),
            wanted("missing-off", false),
            wanted("on-should-be-off", false),
            wanted("off-should-be-on", true),
            wanted("right", true),
        ];
        let desired = Desired {
            installed,
            retired: vec!["old-id".into(), "uninstalled".into(), "not-present".into()],
        };
        let present = HashMap::from([
            ("on-should-be-off".to_string(), true),
            ("off-should-be-on".to_string(), false),
            ("right".to_string(), true),
            ("uninstalled".to_string(), true),
            ("old-id".to_string(), false),
            // A built-in extension of the engine, never installed by Spark.
            ("mhjfbmdgcfjbbpaeojofohoefgiehjai".to_string(), true),
        ]);
        assert_eq!(
            plan(&desired, &present),
            vec![
                Step::Add(0),
                Step::Enable("on-should-be-off".into(), false),
                Step::Enable("off-should-be-on".into(), true),
                Step::Remove("old-id".into()),
                Step::Remove("uninstalled".into()),
            ]
        );
        let only_right = Desired {
            installed: vec![wanted("right", true)],
            retired: Vec::new(),
        };
        assert!(plan(&only_right, &HashMap::from([("right".into(), true)])).is_empty());
    }
}
