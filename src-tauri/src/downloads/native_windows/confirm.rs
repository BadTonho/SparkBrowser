//! Applies the shared file-type policy to save checks on Spark-owned WebView2 downloads.
use super::{DownloadManager, OPERATIONS};
use crate::downloads::security::{self, Level};
use std::{cell::RefCell, collections::HashMap, path::Path};
use tauri::{AppHandle, Manager};
use webview2_com::{
    CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*, SaveFileSecurityCheckStartingEventHandler,
};
use windows_core::Interface;

pub use security::AWAITING as DANGEROUS_STATUS;

/// A save check WebView2 is waiting on, held until the person decides.
struct Pending {
    args: ICoreWebView2SaveFileSecurityCheckStartingEventArgs,
    deferral: ICoreWebView2Deferral,
}
thread_local! {static PENDING: RefCell<HashMap<String, Pending>> = RefCell::new(HashMap::new());}

/// What the person decided about a dangerous file.
pub(super) enum Decision {
    Keep,
    Discard,
}

/// Compares two Windows paths, ignoring the verbatim prefix and letter case.
fn same_path(left: &str, right: &str) -> bool {
    let plain = |path: &str| {
        path.strip_prefix(r"\\?\")
            .unwrap_or(path)
            .replace('/', r"\")
            .to_lowercase()
    };
    plain(left) == plain(right)
}

/// The tracked download a save check is about. Spark saves each native download as
/// `<task id>.part` in its partial folder; any other save keeps the engine's own policy.
fn task_for(app: &AppHandle, path: &str) -> Option<String> {
    let name = Path::new(path).file_name()?.to_str()?;
    let id = name.strip_suffix(".part")?;
    if !OPERATIONS.with(|map| map.borrow().contains_key(id)) {
        return None;
    }
    let record = app.state::<DownloadManager>().record(id).ok()?;
    let owned = super::files::owned_partial(&record).ok()?;
    same_path(&owned.to_string_lossy(), path).then(|| id.to_owned())
}

/// Registers the save check on a page's WebView. Runs on the interface thread.
pub(super) fn install(app: &AppHandle, core: &ICoreWebView2_4) -> webview2_com::Result<()> {
    let Ok(core) = core.cast::<ICoreWebView2_26>() else {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "downloads",
            "dangerous-file confirmation unavailable",
            "downloads::native_windows::confirm::install: the WebView2 runtime has no SaveFileSecurityCheckStarting event; a dangerous file started by a page may wait at 100% without a way to keep it",
        );
        return Ok(());
    };
    let a = app.clone();
    let handler = SaveFileSecurityCheckStartingEventHandler::create(crate::isolate::com::event(
        Box::new(move |_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut path = Default::default();
            unsafe {
                args.FilePath(&mut path)?;
            }
            let path = CoTaskMemPWSTR::from(path).to_string();
            let Some(id) = task_for(&a, &path) else {
                return Ok(());
            };
            let manager = a.state::<DownloadManager>();
            let Ok(record) = manager.record(&id) else {
                return Ok(());
            };
            let risky = record.is_risky();
            let level = a.state::<security::Policy>().get();
            if risky && level == Level::Block {
                unsafe {
                    args.SetCancelSave(true)?;
                }
                crate::error_log::ignored(manager.reject_risk(&a, &id, security::BLOCKED));
                return Ok(());
            }
            if !risky || level == Level::Allow {
                // The engine sees only Spark's `.part` name; Spark judges the real type instead,
                // so a check that would wait on the hidden interface never holds the download.
                unsafe {
                    args.SetSuppressDefaultPolicy(true)?;
                }
                return Ok(());
            }
            let deferral = unsafe { args.GetDeferral()? };
            PENDING.with(|pending| {
                pending.borrow_mut().insert(
                    id.clone(),
                    Pending {
                        args: args.clone(),
                        deferral,
                    },
                )
            });
            if let Err(error) = manager.await_confirmation(&a, &id) {
                settle(&id, Decision::Discard);
                crate::error_log::ignored(Err::<(), _>(error));
                return Ok(());
            }
            OPERATIONS.with(|map| {
                if let Some(operation) = map.borrow_mut().get_mut(&id) {
                    operation.permit.take();
                }
            });
            Ok(())
        }),
    ));
    let mut token = 0;
    unsafe {
        core.add_SaveFileSecurityCheckStarting(&handler, &mut token)?;
    }
    Ok(())
}

/// Answers the save check of a download, if one is waiting. `false` when none was.
pub(super) fn settle(id: &str, decision: Decision) -> bool {
    let Some(pending) = PENDING.with(|map| map.borrow_mut().remove(id)) else {
        return false;
    };
    let decision_result = unsafe {
        match decision {
            Decision::Keep => pending.args.SetSuppressDefaultPolicy(true),
            Decision::Discard => pending.args.SetCancelSave(true),
        }
    };
    if decision_result.is_err() {
        crate::error_log::ignored(unsafe { pending.args.SetCancelSave(true) });
    }
    let completed = unsafe { pending.deferral.Complete() };
    let result = decision_result.and(completed);
    if let Err(error) = result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "downloads",
            "dangerous download answer failed",
            &format!(
                "downloads::native_windows::confirm::settle: WebView2 did not take the answer for download {id}: {error}"
            ),
        );
        return false;
    }
    true
}

/// The person keeps a dangerous file: WebView2 finishes saving it.
pub(super) fn keep(app: &AppHandle, id: &str) -> Result<(), String> {
    let manager = app.state::<DownloadManager>();
    if !PENDING.with(|map| map.borrow().contains_key(id)) {
        return Err("downloads.not_available".into());
    }
    manager.edit(app, id, true, |record| record.risk.native_kept = true)?;
    if !settle(id, Decision::Keep) {
        crate::error_log::ignored(manager.reject_risk(app, id, security::DISCARDED));
        return Err("downloads.not_available".into());
    }
    app.state::<DownloadManager>().update(app, id, |t| {
        if t.status == DANGEROUS_STATUS {
            t.status = "Downloading".into();
        }
    });
    crate::error_log::report(
        crate::error_log::Level::Info,
        "downloads",
        "dangerous download kept",
        &format!("downloads::native_windows::confirm::keep: the person kept download {id}"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_match_without_the_verbatim_prefix_or_case() {
        assert!(same_path(
            r"\\?\C:\Users\A\Downloads\.spark-partials\download-1.part",
            r"c:\users\a\downloads\.spark-partials\download-1.part"
        ));
        assert!(!same_path(r"C:\a\download-1.part", r"C:\b\download-1.part"));
    }
}
