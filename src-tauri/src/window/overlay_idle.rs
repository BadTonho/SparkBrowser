//! Releases an overlay's web view once it has stayed hidden for a while.
//!
//! Popovers, the error card and the autofill surfaces are created the first time they are needed and
//! hidden when they close. Without this they kept their web view (and its share of a renderer process)
//! for as long as Spark ran, even when they were used once. `panel_popover` does the same for the panels
//! with its own idle timer; this is the shared version for the overlays outside it.
//!
//! Each hide schedules a release and makes earlier schedules of the same overlay out of date, so only
//! the last one acts. The release closes nothing while the overlay is open: `is_open` is asked again on
//! the interface thread, right before the close, so an overlay opened meanwhile always survives. The
//! next open creates the web view again, as the first open did.
use crate::isolate::MainThread as _;
use std::collections::BTreeMap;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How long a hidden overlay keeps its web view: long enough for a quick reopen to stay instant.
pub const RETAIN: Duration = Duration::from_secs(60);
/// How long the interface thread may take to close the view before this thread stops waiting.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(10);

/// The latest schedule of each overlay, by label.
static GENERATIONS: crate::sync::Mutex<BTreeMap<String, u64>> =
    crate::sync::Mutex::new(BTreeMap::new());

/// Whether the overlay is created behind `panel_popover::creation_guard`. Only overlays whose creation
/// never runs on the interface thread may take that lock here, since the release waits for that thread.
#[derive(Clone, Copy)]
pub enum Creation {
    Guarded,
    Free,
}

fn next_generation(label: &str) -> Option<u64> {
    let mut generations = GENERATIONS.lock().ok()?;
    let generation = generations.entry(label.to_string()).or_insert(0);
    *generation += 1;
    Some(*generation)
}

fn is_latest(label: &str, generation: u64) -> bool {
    GENERATIONS
        .lock()
        .is_ok_and(|generations| generations.get(label) == Some(&generation))
}

/// Closes the web view `label` after `retain`, unless it was scheduled again or is open by then.
pub fn schedule<F>(app: &AppHandle, label: &str, retain: Duration, creation: Creation, is_open: F)
where
    F: Fn(&AppHandle) -> bool + Send + 'static,
{
    if app.get_webview(label).is_none() {
        return;
    }
    let Some(generation) = next_generation(label) else {
        crate::error_log::warn(&format!("Could not schedule the release of {label}"));
        return;
    };
    let effective_retain = if crate::resources::memory_level::is_ultra_mode() {
        retain.min(Duration::from_secs(2))
    } else {
        retain
    };
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(effective_retain).await;
        crate::error_log::ignored(
            tauri::async_runtime::spawn_blocking(move || {
                release(&app, &label, generation, creation, is_open);
            })
            .await,
        );
    });
}

fn release<F>(app: &AppHandle, label: &str, generation: u64, creation: Creation, is_open: F)
where
    F: Fn(&AppHandle) -> bool + Send + 'static,
{
    // Kept for the whole release, so a creation waits for the close instead of reusing a closing view.
    let _creating = match creation {
        Creation::Guarded => match super::panel_popover::creation_guard() {
            Ok(guard) => Some(guard),
            Err(error) => {
                crate::error_log::warn(&format!("Could not release {label}: {error}"));
                return;
            }
        },
        Creation::Free => None,
    };
    if !is_latest(label, generation) || is_open(app) {
        return;
    }
    let (finished, wait) = std::sync::mpsc::channel();
    let main_app = app.clone();
    let main_label = label.to_string();
    let sent = app.run_on_main_thread_isolated(move || {
        if !is_open(&main_app) {
            if let Some(view) = main_app.get_webview(&main_label) {
                match view.close() {
                    Ok(()) => {
                        #[cfg(target_os = "linux")]
                        super::linux_layout::remove_child(&main_app, &main_label);
                    }
                    Err(error) => {
                        crate::error_log::warn(&format!("Could not release {main_label}: {error}"));
                    }
                }
            }
        }
        crate::error_log::ignored(finished.send(()));
    });
    match sent {
        // Never without a limit: with `Creation::Guarded` every popover waits behind this thread.
        Ok(()) => {
            if let Err(error) = wait.recv_timeout(CLOSE_TIMEOUT) {
                crate::error_log::warn(&format!(
                    "The interface thread did not release {label} in time: {error}"
                ));
            }
        }
        Err(error) => crate::error_log::warn(&format!("Could not release {label}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_schedule_of_an_overlay_acts() {
        let first = next_generation("overlay-idle-test").unwrap();
        let second = next_generation("overlay-idle-test").unwrap();
        assert!(!is_latest("overlay-idle-test", first));
        assert!(is_latest("overlay-idle-test", second));
        // Another overlay has its own count.
        let other = next_generation("overlay-idle-other").unwrap();
        assert!(is_latest("overlay-idle-other", other));
        assert!(is_latest("overlay-idle-test", second));
    }
}
