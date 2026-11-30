//! The menu of the taskbar icon (the Windows jump list): most visited sites, recently closed tabs
//! and the tasks "New window" and "New private window".
//!
//! Only the Default profile publishes it. Private windows, other profiles and the profile picker
//! never touch it, so they neither show anything there nor erase what is there. Sites are left out
//! while the profile has an app lock, while history is never kept and when the setting is off.
//!
//! Everything runs on a thread of its own: the data is copied from the database, the lock is
//! released, and only then is Windows asked to rebuild the list. A failure here stays here.
//! On Linux the two tasks are static desktop actions (`resources/linux/spark.desktop`).
pub mod entries;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod windows;

use crate::error_log::{self, Level};
use crate::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use tauri::{AppHandle, Manager};

/// Several changes in a row (a page that redirects, many tabs closing) rebuild the list once.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);
const NATIVE_TESTS_IDENTIFIER: &str = "org.spark.browser.native-tests";

/// Managed state of the menu.
pub struct TaskbarService {
    wake: Mutex<Option<SyncSender<()>>>,
    sites_enabled: AtomicBool,
    /// The interface language, once the interface has said it.
    language: Mutex<Option<String>>,
}

impl Default for TaskbarService {
    fn default() -> Self {
        Self {
            wake: Mutex::new(None),
            sites_enabled: AtomicBool::new(true),
            language: Mutex::new(None),
        }
    }
}

impl TaskbarService {
    pub fn sites_enabled(&self) -> bool {
        self.sites_enabled.load(Ordering::Acquire)
    }

    pub fn set_sites_enabled(&self, enabled: bool) {
        self.sites_enabled.store(enabled, Ordering::Release);
    }
}

/// The identity Windows groups windows and the menu by. It matches the one the installer writes on
/// the shortcuts. Development builds use their own, so they do not replace the installed menu.
pub fn app_id(identifier: &str) -> String {
    if cfg!(debug_assertions) {
        format!("{identifier}.dev")
    } else {
        identifier.to_string()
    }
}

/// Must run before the first window exists.
pub fn identify_process(identifier: &str) {
    #[cfg(windows)]
    if let Err(error) = windows::set_process_app_id(&app_id(identifier)) {
        error_log::report(
            Level::Warning,
            "taskbar",
            "Spark could not set its taskbar identity",
            &error,
        );
    }
    #[cfg(not(windows))]
    let _ = identifier;
}

/// Whether this process publishes a menu with sites.
pub fn supported(app: &AppHandle) -> bool {
    cfg!(windows)
        && !cfg!(test)
        && app.config().identifier != NATIVE_TESTS_IDENTIFIER
        && crate::profile::is_default_profile(app)
        && app
            .try_state::<crate::profile::ProfileRole>()
            .is_none_or(|role| !role.is_picker())
        && app
            .try_state::<crate::private_session::PrivateRole>()
            .is_none_or(|role| !role.is_private())
}

/// Starts the thread that publishes the menu. Call once the database is open.
pub fn start(app: &AppHandle) {
    if !supported(app) {
        return;
    }
    let Some(service) = app.try_state::<TaskbarService>() else {
        return;
    };
    let (wake, signals) = mpsc::sync_channel(1);
    let worker = app.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("spark-taskbar".into())
        .spawn(move || run(worker, signals))
    {
        error_log::report(
            Level::Warning,
            "taskbar",
            "The taskbar icon menu will not be updated: its thread could not start",
            &error.to_string(),
        );
        return;
    }
    match service.wake.lock() {
        Ok(mut slot) => *slot = Some(wake),
        Err(error) => {
            error_log::report(
                Level::Warning,
                "taskbar",
                "The taskbar icon menu will not be updated",
                &error.to_string(),
            );
            return;
        }
    }
    refresh(app);
}

/// Asks for the menu to be rebuilt. It never blocks, and does nothing in processes without a menu.
pub fn refresh(app: &AppHandle) {
    let Some(service) = app.try_state::<TaskbarService>() else {
        return;
    };
    if let Ok(wake) = service.wake.lock() {
        if let Some(wake) = wake.as_ref() {
            // A full channel already holds a request that will see the latest data.
            let _already_queued = wake.try_send(());
        }
    };
}

/// The interface language changed.
pub fn set_language(app: &AppHandle, language: &str) {
    let Some(service) = app.try_state::<TaskbarService>() else {
        return;
    };
    if let Ok(mut current) = service.language.lock() {
        if current.as_deref() == Some(language) {
            return;
        }
        *current = Some(language.to_string());
    }
    refresh(app);
}

fn run(app: AppHandle, signals: Receiver<()>) {
    #[cfg(windows)]
    {
        let mut publisher = match windows::Publisher::new(&app) {
            Ok(publisher) => publisher,
            Err(error) => {
                error_log::report(
                    Level::Warning,
                    "taskbar",
                    "The taskbar icon menu is unavailable",
                    &error,
                );
                return;
            }
        };
        while signals.recv().is_ok() {
            std::thread::sleep(SETTLE);
            while signals.try_recv().is_ok() {}
            crate::isolate::run(|| {
                if let Err(error) =
                    entries::collect(&app).and_then(|content| publisher.publish(&content))
                {
                    error_log::report(
                        Level::Warning,
                        "taskbar",
                        "The taskbar icon menu could not be updated",
                        &error,
                    );
                }
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, SETTLE);
        while signals.recv().is_ok() {}
    }
}
