//! Dangerous files started by a page. Before saving them, WebView2 runs a security check that
//! waits for an answer in its own download interface, which Spark hides, so the download would
//! stay at 100% forever. Spark asks instead: the download waits as [`DANGEROUS_STATUS`] until the
//! person keeps or discards it from the Downloads list.
use super::{DownloadManager, OPERATIONS};
use std::{cell::RefCell, collections::HashMap, path::Path};
use tauri::{AppHandle, Manager};
use webview2_com::{
    CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*, SaveFileSecurityCheckStartingEventHandler,
};
use windows_core::Interface;

/// Status of a download that waits for the person to keep or discard a dangerous file.
pub const DANGEROUS_STATUS: &str = "AwaitingConfirmation";

/// File types that can run code or change the system when opened on Windows, after the list of
/// dangerous types browsers warn about. Every other type is saved without asking.
const DANGEROUS: &[&str] = &[
    "ade",
    "adp",
    "app",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bas",
    "bat",
    "chm",
    "cmd",
    "com",
    "cpl",
    "crt",
    "dll",
    "drv",
    "gadget",
    "hta",
    "inf",
    "ins",
    "isp",
    "jar",
    "js",
    "jse",
    "lnk",
    "mad",
    "maf",
    "mag",
    "mam",
    "maq",
    "mar",
    "mas",
    "mat",
    "mau",
    "mav",
    "maw",
    "mda",
    "mdb",
    "mde",
    "mdt",
    "mdw",
    "mdz",
    "msc",
    "msh",
    "msh1",
    "msh2",
    "mshxml",
    "msh1xml",
    "msh2xml",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "ocx",
    "pcd",
    "pif",
    "plg",
    "prf",
    "prg",
    "ps1",
    "ps1xml",
    "ps2",
    "ps2xml",
    "psc1",
    "psc2",
    "psd1",
    "psm1",
    "reg",
    "scf",
    "scr",
    "sct",
    "shb",
    "shs",
    "sys",
    "url",
    "vb",
    "vbe",
    "vbs",
    "vsix",
    "ws",
    "wsc",
    "wsf",
    "wsh",
    "xbap",
    "exe",
];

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

/// Whether a file name has one of the [`DANGEROUS`] types.
pub fn is_dangerous(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| DANGEROUS.contains(&ext.to_ascii_lowercase().as_str()))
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
            let (name, tab_id) = (record.task.file_name, record.tab_id);
            if !is_dangerous(&name) {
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
            manager.update(&a, &id, |t| t.status = DANGEROUS_STATUS.into());
            // Only the window of the tab that started it shows the question.
            crate::error_log::ignored(crate::security::emit_shell_for_tab(
                &a,
                &tab_id,
                "download-needs-confirmation",
                &id,
            ));
            crate::error_log::report(
                crate::error_log::Level::Info,
                "downloads",
                "dangerous download waiting for confirmation",
                &format!(
                    "downloads::native_windows::confirm: download {id} ({name}) is a type that can harm the computer; it waits until the person keeps or discards it"
                ),
            );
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
    let result = unsafe {
        match decision {
            Decision::Keep => pending.args.SetSuppressDefaultPolicy(true),
            Decision::Discard => pending.args.SetCancelSave(true),
        }
        .and_then(|_| pending.deferral.Complete())
    };
    if let Err(error) = result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "downloads",
            "dangerous download answer failed",
            &format!(
                "downloads::native_windows::confirm::settle: WebView2 did not take the answer for download {id}: {error}"
            ),
        );
    }
    true
}

/// The person keeps a dangerous file: WebView2 finishes saving it.
pub(super) fn keep(app: &AppHandle, id: &str) -> Result<(), String> {
    if !settle(id, Decision::Keep) {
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
    fn dangerous_types_are_recognised_whatever_their_case() {
        assert!(is_dangerous("download-MinecraftInstaller.exe"));
        assert!(is_dangerous("Setup.MSI"));
        assert!(is_dangerous("script.ps1"));
        assert!(!is_dangerous("photo.png"));
        assert!(!is_dangerous("archive.zip"));
        assert!(!is_dangerous("no-extension"));
    }

    #[test]
    fn paths_match_without_the_verbatim_prefix_or_case() {
        assert!(same_path(
            r"\\?\C:\Users\A\Downloads\.spark-partials\download-1.part",
            r"c:\users\a\downloads\.spark-partials\download-1.part"
        ));
        assert!(!same_path(r"C:\a\download-1.part", r"C:\b\download-1.part"));
    }
}
