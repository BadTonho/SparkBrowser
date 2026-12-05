//! One process-scoped audio analyzer shared by visible, authenticated new-tab documents.
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod pulse;
mod spectrum;
#[cfg(windows)]
mod windows;
use crate::sync::Mutex;
use crate::{database::new_tab_repo::AudioBackground, window::new_tab::audio::Consumer};
#[cfg(target_os = "linux")]
use linux as platform;
use serde::Serialize;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
#[cfg(windows)]
use windows as platform;

#[derive(Default)]
struct State {
    preferences: AudioBackground,
    consumers: HashMap<String, Consumer>,
    generation: u64,
    sequence: u64,
}
#[derive(Default)]
pub struct Visualizer {
    state: Mutex<State>,
    /// The analyzer thread, woken when it may have work again.
    worker: std::sync::OnceLock<std::thread::Thread>,
}
/// With the analyzer off or no new tab listening, the thread waits for [`wake`] instead of
/// checking five times a second for the whole session. This is only a safety net.
const IDLE_WAKE: Duration = Duration::from_secs(30);
/// Tells the analyzer thread to look again now: a new tab started listening or the settings changed.
fn wake(app: &AppHandle) {
    if let Some(worker) = app.state::<Visualizer>().worker.get() {
        worker.unpark();
    }
}
#[derive(Serialize)]
struct Frame {
    generation: u64,
    sequence: u64,
    status: &'static str,
    bands: [f32; spectrum::BANDS],
}
fn private(app: &AppHandle) -> bool {
    app.try_state::<crate::private_session::PrivateRole>()
        .is_some_and(|r| r.is_private())
}
pub fn configure(app: &AppHandle, preferences: &AudioBackground) {
    let service = app.state::<Visualizer>();
    if let Ok(mut s) = service.state.lock() {
        let preferences = if private(app) {
            AudioBackground::default()
        } else {
            preferences.clone()
        };
        if s.preferences != preferences {
            s.preferences = preferences;
            s.generation += 1;
        }
    };
    wake(app);
}
pub(crate) fn subscribe(app: &AppHandle, consumer: Consumer) {
    if private(app) || !consumer.visible(app) {
        return;
    }
    if let Ok(mut s) = app.state::<Visualizer>().state.lock() {
        s.consumers.insert(consumer.label.clone(), consumer);
    }
    wake(app);
}
pub fn unsubscribe(app: &AppHandle, label: &str) {
    if let Ok(mut s) = app.state::<Visualizer>().state.lock() {
        s.consumers.remove(label);
    }
}
pub fn start(app: &AppHandle) {
    if private(app) {
        return;
    }
    let thread_app = app.clone();
    let worker = std::thread::spawn(move || run(thread_app));
    if app
        .state::<Visualizer>()
        .worker
        .set(worker.thread().clone())
        .is_err()
    {
        crate::error_log::warn("Audio visualizer: a second analyzer thread was started");
    }
}
fn audible(app: &AppHandle) -> bool {
    // Music from a tab: the equalizer follows only that tab.
    let followed = app
        .state::<Visualizer>()
        .state
        .lock()
        .ok()
        .and_then(|s| s.preferences.music.followed_tab().map(str::to_owned));
    app.state::<super::MediaService>()
        .snapshot(app)
        .is_ok_and(|s| {
            s.tabs.iter().any(|t| {
                followed.as_deref().is_none_or(|id| t.tab_id == id)
                    && t.audible
                    && !t.muted
                    && t.volume > 0
            })
        })
}
#[cfg(any(windows, target_os = "linux"))]
fn run(app: AppHandle) {
    #[cfg(windows)]
    let apartment = platform::Apartment::enter();
    let mut backend: Option<platform::Backend> = None;
    let mut roots = Vec::new();
    let mut next_probe = Instant::now();
    let mut previous_idle = None;
    loop {
        if app.state::<crate::shutdown::ShutdownService>().blocked() {
            // A protected-close review can be cancelled. Pause rather than permanently
            // terminating the worker, and release capture while shutdown is pending.
            drop(backend.take());
            roots.clear();
            next_probe = Instant::now();
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let service = app.state::<Visualizer>();
        // Only a copy is taken under the lock. Asking whether a window is visible is answered by the
        // main thread, and the main thread may be waiting for this very lock (a new tab replacing an
        // old one unsubscribes from here); holding the lock across that question deadlocks the app.
        let (enabled, snapshot, generation) = {
            let state = crate::error_log::lock(&service.state);
            (
                state.preferences.enabled,
                state.consumers.values().cloned().collect::<Vec<_>>(),
                state.generation,
            )
        };
        let stale: Vec<(String, String)> = snapshot
            .iter()
            .filter(|c| !c.current(&app))
            .map(|c| (c.label.clone(), c.token.clone()))
            .collect();
        if !stale.is_empty() {
            let mut state = crate::error_log::lock(&service.state);
            for (label, token) in &stale {
                // A newer subscription under the same label is not stale.
                if state
                    .consumers
                    .get(label)
                    .is_some_and(|c| &c.token == token)
                {
                    state.consumers.remove(label);
                }
            }
        }
        // Nobody can show the spectrum: wait to be woken instead of checking again shortly.
        let unwatched = !enabled || snapshot.len() == stale.len();
        let consumers: Vec<_> = snapshot
            .into_iter()
            .filter(|c| !stale.iter().any(|(label, _)| label == &c.label) && c.visible(&app))
            .collect();
        let active = enabled && !consumers.is_empty() && audible(&app);
        let (status, bands) = if !active {
            backend = None;
            roots.clear();
            next_probe = Instant::now();
            ("idle", [0.0; spectrum::BANDS])
        } else {
            if Instant::now() >= next_probe {
                let found = platform::roots(&app);
                if found != roots || backend.is_none() {
                    drop(backend.take());
                    #[cfg(windows)]
                    let opened = if apartment.is_ok() {
                        platform::Backend::open(&found)
                    } else {
                        Err("audio_unavailable")
                    };
                    #[cfg(target_os = "linux")]
                    let opened = platform::Backend::open(&found);
                    if let Err(reason) = &opened {
                        unavailable("could not open the audio capture", reason);
                    }
                    backend = opened.ok();
                    roots = found;
                }
                next_probe = Instant::now() + Duration::from_secs(2);
            }
            match backend.as_mut().map(platform::Backend::read) {
                Some(Ok(bands)) => ("ready", bands),
                failed => {
                    if let Some(Err(reason)) = failed {
                        unavailable("could not read the playing tab's audio", reason);
                    }
                    backend = None;
                    ("audio_unavailable", [0.0; spectrum::BANDS])
                }
            }
        };
        // Disabled consumers receive one clear frame, never the stale spectrum.
        let deliver = active || previous_idle != Some((generation, consumers.len()));
        if deliver {
            let mut state = crate::error_log::lock(&service.state);
            if state.generation == generation {
                state.sequence += 1;
                let frame = Frame {
                    generation,
                    sequence: state.sequence,
                    status,
                    bands,
                };
                drop(state);
                for consumer in &consumers {
                    consumer.deliver(&app, &frame);
                }
            }
        }
        previous_idle = if active {
            None
        } else {
            Some((generation, consumers.len()))
        };
        if unwatched {
            std::thread::park_timeout(IDLE_WAKE);
        } else {
            std::thread::sleep(Duration::from_millis(if active { 50 } else { 200 }));
        }
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
fn run(_app: AppHandle) {}

/// The equalizer goes blank when capture fails; the log says why. Repeats are limited by the log.
#[cfg(any(windows, target_os = "linux"))]
fn unavailable(step: &str, reason: &str) {
    crate::error_log::report(
        crate::error_log::Level::Warning,
        "audio-background",
        &format!("Audio background {step}"),
        reason,
    );
}
