//! Linux clipboard through GTK (X11 and Wayland). GTK must be used from the main thread.
use crate::isolate::MainThread as _;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

/// A SHA-256 digest of what the vault copied, so the text itself is not kept.
pub type Mark = [u8; 32];

/// GTK serves the copy from this process, so it disappears when the browser exits (unless a
/// clipboard manager took a copy, which the vault cannot reach once the process is gone).
pub const CLEAR_ON_EXIT: bool = false;

fn digest(text: &str) -> Mark {
    Sha256::digest(text.as_bytes()).into()
}

fn clipboard() -> gtk::Clipboard {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD)
}

pub async fn run<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.run_on_main_thread_isolated(move || {
        if sender.send(work()).is_err() {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "vault",
                "the clipboard result arrived after its caller stopped waiting",
                "",
            );
        }
    })
    .map_err(|error| format!("reaching the main thread failed: {error}"))?;
    tokio::time::timeout(std::time::Duration::from_secs(5), receiver)
        .await
        .map_err(|_| "the main thread did not finish the clipboard task within 5s".to_string())?
        .map_err(|_| "the main thread dropped the clipboard task".to_string())
}

/// The target KDE's Klipper (and other clipboard managers that follow it) reads to leave a copy out of
/// their history: its value `secret` marks the copy as a password.
const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";
/// The text targets GTK's own `set_text` offers, so every program can still paste the copy.
const TEXT_TARGETS: [&str; 6] = [
    "UTF8_STRING",
    "text/plain;charset=utf-8",
    "text/plain",
    "STRING",
    "TEXT",
    "COMPOUND_TEXT",
];
const TEXT_INFO: u32 = 0;
const HINT_INFO: u32 = 1;

/// Offers the text together with the password-manager hint, so clipboard managers that honour it do not
/// keep the copy in their history. The text stays in this process (wiped when it is replaced) and is
/// served to whoever pastes, like GTK's `set_text`.
pub fn write(text: &str) -> Result<Mark, String> {
    use gtk::{TargetEntry, TargetFlags};
    let mut targets: Vec<TargetEntry> = TEXT_TARGETS
        .iter()
        .map(|target| TargetEntry::new(target, TargetFlags::empty(), TEXT_INFO))
        .collect();
    targets.push(TargetEntry::new(
        PASSWORD_HINT,
        TargetFlags::empty(),
        HINT_INFO,
    ));
    let held = zeroize::Zeroizing::new(text.to_owned());
    let served = clipboard().set_with_data(&targets, move |_, selection, info| {
        if info == HINT_INFO {
            selection.set(&gtk::gdk::Atom::intern(PASSWORD_HINT), 8, b"secret");
        } else if !selection.set_text(held.as_str()) {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "vault",
                "GTK could not hand the copied vault text to the program pasting it",
                "",
            );
        }
    });
    if !served {
        return Err("GTK refused to take ownership of the clipboard for the vault copy".into());
    }
    Ok(digest(text))
}

/// Empties the clipboard if it still holds what the vault copied. Returns whether it did.
pub fn clear_if_unchanged(mark: Mark) -> Result<bool, String> {
    let clipboard = clipboard();
    match clipboard.wait_for_text() {
        Some(current) if digest(current.as_str()) == mark => {
            clipboard.set_text("");
            Ok(true)
        }
        _ => Ok(false),
    }
}
