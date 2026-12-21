//! A web engine process that dies must not take more of Spark with it than it has to. Every WebView
//! reports here (see `security::harden`), the failure is logged, and what was lost is rebuilt: a
//! page, a panel, the interface of one window, or, only when the engine behind the interface is
//! gone, the whole application.
use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Failures of the same thing are counted inside this window, so recovery cannot loop.
const WINDOW: Duration = Duration::from_secs(60);
const RECOVERIES_PER_WINDOW: usize = 3;
/// The old engine process needs a moment to release its data folder before a view is created again.
const SETTLE: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The engine process behind this WebView ended: the WebView itself is gone.
    Engine,
    /// The engine process was ended from outside Spark (Windows: from Task Manager, for instance).
    /// Someone asked for it to stop, so Spark closes instead of starting again.
    EngineEnded,
    /// The process that draws the document ended. The WebView survives and can load again.
    Renderer,
    /// The engine says the renderer is slow to answer. `interface_watch` decides what to do.
    Unresponsive,
    /// The interface has been silent for too long, with its processes alive.
    Hung,
    /// Interrupting and reloading it did not bring it back.
    StillHung,
    /// A helper (frame, graphics, utility). The engine replaces it by itself.
    Helper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The interface of a browser window.
    Interface,
    /// The page of a tab.
    Page,
    /// A panel, menu or other internal layer. It is created again when next used.
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    /// Nothing to rebuild.
    None,
    /// The page keeps the engine's error screen, which offers to load it again.
    LeaveErrorPage,
    RecreatePage,
    ReloadInterface,
    DiscardPanel,
    RestartApplication,
    /// Close Spark: its engine was ended on purpose.
    Quit,
    /// It keeps failing: rebuilding again would only loop.
    GiveUp,
}

/// What to rebuild. `recent` counts this failure and the earlier ones of the same view in `WINDOW`.
pub fn decide(failure: Failure, view: View, recent: usize) -> Recovery {
    let looping = recent > RECOVERIES_PER_WINDOW;
    match (failure, view) {
        // Every view loses the same engine; the first report closes Spark.
        (Failure::EngineEnded, _) => Recovery::Quit,
        (Failure::Unresponsive | Failure::Helper, _) => Recovery::None,
        (Failure::Renderer, View::Page) => Recovery::LeaveErrorPage,
        (Failure::Engine | Failure::StillHung, View::Interface) => Recovery::RestartApplication,
        (Failure::Renderer | Failure::Hung, View::Interface) if looping => {
            Recovery::RestartApplication
        }
        (Failure::Renderer | Failure::Hung, View::Interface) => Recovery::ReloadInterface,
        // Only interfaces are watched for silence: a slow site affects its own tab only.
        (Failure::Hung | Failure::StillHung, _) => Recovery::None,
        (_, View::Panel) => Recovery::DiscardPanel,
        (Failure::Engine, View::Page) if looping => Recovery::GiveUp,
        (Failure::Engine, View::Page) => Recovery::RecreatePage,
    }
}

pub fn view_of(label: &str) -> View {
    if crate::state::tab_model::is_window_label(label) {
        View::Interface
    } else if label.starts_with(crate::window::webview_manager::CONTENT_WEBVIEW_PREFIX) {
        View::Page
    } else {
        View::Panel
    }
}

#[derive(Default)]
pub struct ProcessFailures {
    recent: Mutex<HashMap<String, Vec<Instant>>>,
    restarting: AtomicBool,
}

impl ProcessFailures {
    fn count(&self, label: &str, now: Instant) -> usize {
        let mut recent = self.recent.guard();
        let times = recent.entry(label.to_string()).or_default();
        times.retain(|time| now.duration_since(*time) < WINDOW);
        times.push(now);
        times.len()
    }
}

/// Called from the engine's own callback, on the interface thread: the work happens later, so the
/// engine is never re-entered from inside its notification.
pub fn handle(app: &AppHandle, label: &str, failure: Failure, details: String) {
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        recover(&app, &label, failure, &details).await;
    });
}

async fn recover(app: &AppHandle, label: &str, failure: Failure, details: &str) {
    let Some(service) = app.try_state::<ProcessFailures>() else {
        return;
    };
    // While the application restarts, every other view reports the same loss.
    if service.restarting.load(Ordering::Acquire) {
        return;
    }
    let view = view_of(label);
    let recent = service.count(label, Instant::now());
    let recovery = decide(failure, view, recent);
    report(label, failure, recovery, details);
    let outcome = match recovery {
        Recovery::None | Recovery::LeaveErrorPage | Recovery::GiveUp => Ok(()),
        Recovery::DiscardPanel => discard_panel(app, label),
        Recovery::RecreatePage => recreate_page(app, label).await,
        Recovery::ReloadInterface if failure == Failure::Hung => unfreeze(app, label).await,
        Recovery::ReloadInterface => reload_interface(app, label),
        Recovery::RestartApplication => {
            service.restarting.store(true, Ordering::Release);
            super::engine_restart::restart(app)
        }
        Recovery::Quit => {
            // Tabs are saved as they change, so the next start brings them back.
            service.restarting.store(true, Ordering::Release);
            app.exit(0);
            Ok(())
        }
    };
    if let Err(error) = outcome {
        crate::error_log::report(
            crate::error_log::Level::Critical,
            "webview-process",
            &format!("Could not recover {label} after a process failure: {error}"),
            "",
        );
    }
}

fn report(label: &str, failure: Failure, recovery: Recovery, details: &str) {
    use crate::error_log::Level;
    let level = match (recovery, failure) {
        (Recovery::RestartApplication | Recovery::GiveUp, _) => Level::Critical,
        (Recovery::Quit, _) => Level::Info,
        (Recovery::None, Failure::Helper) => Level::Warning,
        _ => Level::Error,
    };
    let what = match failure {
        Failure::Engine => "The web engine process ended",
        Failure::EngineEnded => "The web engine process was ended from outside Spark",
        Failure::Renderer => "The process drawing a web view ended",
        Failure::Unresponsive => "The process drawing a web view stopped answering",
        Failure::Helper => "A helper process of the web engine ended",
        Failure::Hung => "A web view stopped answering",
        Failure::StillHung => "A web view still does not answer after being reloaded",
    };
    let then = match recovery {
        Recovery::None => "nothing needs rebuilding",
        Recovery::LeaveErrorPage => "the tab shows an error page that can be reloaded",
        Recovery::RecreatePage => "the page is being opened again",
        Recovery::ReloadInterface => "the interface is being reloaded",
        Recovery::DiscardPanel => "the panel was discarded and opens again when used",
        Recovery::RestartApplication => "Spark is restarting",
        Recovery::Quit => "Spark is closing instead of restarting",
        Recovery::GiveUp => "it keeps failing, so it was not opened again",
    };
    crate::error_log::report(
        level,
        "webview-process",
        &format!("{what} ({label}): {then}"),
        details,
    );
}

/// A frozen interface is not reached by a reload. Its process is ended instead, and the engine's
/// report of that loss loads it again. Where the process cannot be told apart, it is only reloaded.
async fn unfreeze(app: &AppHandle, label: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let view = app
            .get_webview(label)
            .ok_or("the interface WebView no longer exists")?;
        match super::stuck_renderer::end(&view).await {
            Ok(()) => return Ok(()),
            Err(error) => crate::error_log::warn(&format!(
                "Could not end the frozen process of {label}, reloading it instead: {error}"
            )),
        }
    }
    reload_interface(app, label)
}

fn discard_panel(app: &AppHandle, label: &str) -> Result<(), String> {
    crate::window::overlay_host::dismiss_label(app, label);
    if let Some(view) = app.get_webview(label) {
        // A panel in a window of its own (a pop-up, for instance) goes away with that window.
        let window = view.window();
        if window.label() == label && !crate::state::tab_model::is_window_label(label) {
            window.destroy().map_err(|e| e.to_string())?;
        } else {
            view.close().map_err(|e| e.to_string())?;
            #[cfg(target_os = "linux")]
            crate::window::linux_layout::remove_child(app, label);
        }
    }
    Ok(())
}

async fn recreate_page(app: &AppHandle, label: &str) -> Result<(), String> {
    let Some(tab_id) = label.strip_prefix(crate::window::webview_manager::CONTENT_WEBVIEW_PREFIX)
    else {
        return Err("not a tab view".into());
    };
    tokio::time::sleep(SETTLE).await;
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let _operation = state.session().operation().await;
    crate::window::webview_manager::close_tab_webview(app, tab_id)?;
    crate::window::webview_manager::sync_all_webviews(app, &state)
}

fn reload_interface(app: &AppHandle, window_id: &str) -> Result<(), String> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    // The reloaded interface starts with nothing open, so nothing may keep covering the page.
    crate::window::overlay_host::release_window(app, window_id);
    if let Ok(mut overlay) = state.surfaces().is_overlay_open().lock() {
        *overlay = false;
    }
    let view = app
        .get_webview(window_id)
        .ok_or("the interface WebView no longer exists")?;
    view.reload().map_err(|e| e.to_string())?;
    crate::window::webview_manager::sync_all_webviews(app, &state)
}

#[cfg(windows)]
pub fn install(app: &AppHandle, view: &tauri::Webview) -> Result<(), String> {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
    let app = app.clone();
    let label = view.label().to_string();
    view.with_webview_isolated(move |platform| {
        let watched = label.clone();
        let result = (|| -> windows_core::Result<()> {
            let core = unsafe { platform.controller().CoreWebView2()? };
            let handler = ProcessFailedEventHandler::create(crate::isolate::com::event(Box::new(
                move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    unsafe { args.ProcessFailedKind(&mut kind)? };
                    // Why and how it ended (older engines do not say: then it counts as a failure).
                    let (reason, exit_code) = windows_core::Interface::cast::<
                        ICoreWebView2ProcessFailedEventArgs2,
                    >(&args)
                    .ok()
                    .map_or((None, None), |args| {
                        let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
                        let mut code = 0;
                        (
                            unsafe { args.Reason(&mut reason) }.ok().map(|()| reason),
                            unsafe { args.ExitCode(&mut code) }.ok().map(|()| code),
                        )
                    });
                    let failure = match kind {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                            if ended_from_outside(reason, exit_code) =>
                        {
                            Failure::EngineEnded
                        }
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Failure::Engine,
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Failure::Renderer,
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                            Failure::Unresponsive
                        }
                        _ => Failure::Helper,
                    };
                    handle(
                        &app,
                        &watched,
                        failure,
                        format!(
                            "engine failure kind {}, reason {}, exit code {}",
                            kind.0,
                            reason.map_or("unknown".into(), |reason| reason.0.to_string()),
                            exit_code.map_or("unknown".into(), |code| format!("{code:#x}")),
                        ),
                    );
                    Ok(())
                },
            )));
            let mut registration = 0;
            unsafe { core.add_ProcessFailed(&handler, &mut registration) }
        })();
        if let Err(error) = result {
            crate::error_log::warn(&format!(
                "Could not watch the processes of {label}: {error}"
            ));
        }
    })
    .map_err(|e| e.to_string())
}

/// Whether the engine process was ended by someone else (Task Manager, `taskkill`, a script) rather
/// than failing. For the engine's main process WebView2 reports no reason (`UNEXPECTED`), so its exit
/// code decides: ending a process from outside gives it the code the caller chooses, 1 for Task
/// Manager and `taskkill` (also Chromium's "killed" code) and -1 for .NET and PowerShell, while a
/// crash ends it with the exception's code (0xC0000005 and the like) and running out of memory or
/// failing to start have codes and reasons of their own.
#[cfg(windows)]
fn ended_from_outside(
    reason: Option<
        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_REASON,
    >,
    exit_code: Option<i32>,
) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    reason == Some(COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED)
        || (matches!(exit_code, Some(1 | -1))
            && reason.is_none_or(|reason| reason == COREWEBVIEW2_PROCESS_FAILED_REASON_UNEXPECTED))
}

#[cfg(target_os = "linux")]
pub fn install(app: &AppHandle, view: &tauri::Webview) -> Result<(), String> {
    use webkit2gtk::WebViewExt;
    let app = app.clone();
    let label = view.label().to_string();
    view.with_webview_isolated(move |platform| {
        platform
            .inner()
            .connect_web_process_terminated(move |_, reason| {
                crate::isolate::run(|| {
                    // WebKitGTK keeps the view and has no separate engine process to lose.
                    handle(&app, &label, Failure::Renderer, format!("{reason:?}"));
                });
            });
    })
    .map_err(|e| e.to_string())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn install(_app: &AppHandle, _view: &tauri::Webview) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_a_tab_or_a_panel_never_restarts_spark() {
        for failure in [
            Failure::Hung,
            Failure::StillHung,
            Failure::Engine,
            Failure::EngineEnded,
            Failure::Renderer,
            Failure::Unresponsive,
            Failure::Helper,
        ] {
            for view in [View::Page, View::Panel] {
                for recent in [1, 10] {
                    assert_ne!(
                        decide(failure, view, recent),
                        Recovery::RestartApplication,
                        "{failure:?} {view:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_loss_rebuilds_only_what_was_lost() {
        use Failure::*;
        assert_eq!(decide(Renderer, View::Page, 1), Recovery::LeaveErrorPage);
        assert_eq!(decide(Engine, View::Page, 1), Recovery::RecreatePage);
        assert_eq!(decide(Renderer, View::Panel, 1), Recovery::DiscardPanel);
        assert_eq!(decide(Engine, View::Panel, 1), Recovery::DiscardPanel);
        assert_eq!(
            decide(Renderer, View::Interface, 1),
            Recovery::ReloadInterface
        );
        assert_eq!(
            decide(Engine, View::Interface, 1),
            Recovery::RestartApplication
        );
        assert_eq!(decide(Helper, View::Interface, 9), Recovery::None);
        assert_eq!(decide(Unresponsive, View::Interface, 9), Recovery::None);
        assert_eq!(decide(Hung, View::Interface, 1), Recovery::ReloadInterface);
        assert_eq!(
            decide(StillHung, View::Interface, 1),
            Recovery::RestartApplication
        );
    }

    #[test]
    fn an_engine_ended_from_outside_closes_spark_instead_of_restarting_it() {
        for view in [View::Interface, View::Page, View::Panel] {
            for recent in [1, 10] {
                assert_eq!(decide(Failure::EngineEnded, view, recent), Recovery::Quit);
            }
        }
        // A crash still restarts.
        assert_eq!(
            decide(Failure::Engine, View::Interface, 1),
            Recovery::RestartApplication
        );
    }

    #[cfg(windows)]
    #[test]
    fn only_an_engine_ended_by_someone_else_counts_as_ended_from_outside() {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        let unexpected = Some(COREWEBVIEW2_PROCESS_FAILED_REASON_UNEXPECTED);
        // Measured on 2026-12-10: PowerShell's Stop-Process on the engine gave reason 0, code -1.
        assert!(ended_from_outside(unexpected, Some(-1)));
        assert!(ended_from_outside(unexpected, Some(1)));
        assert!(ended_from_outside(None, Some(1)));
        assert!(ended_from_outside(
            Some(COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED),
            None
        ));
        // Crashes: an access violation, a stack overrun, a failed check.
        for code in [0xC000_0005_u32, 0xC000_0409, 0x8000_0003] {
            assert!(!ended_from_outside(unexpected, Some(code as i32)));
        }
        assert!(!ended_from_outside(unexpected, Some(0)));
        assert!(!ended_from_outside(unexpected, None));
        for reason in [
            COREWEBVIEW2_PROCESS_FAILED_REASON_CRASHED,
            COREWEBVIEW2_PROCESS_FAILED_REASON_OUT_OF_MEMORY,
            COREWEBVIEW2_PROCESS_FAILED_REASON_LAUNCH_FAILED,
        ] {
            assert!(!ended_from_outside(Some(reason), Some(1)));
        }
    }

    #[test]
    fn repeated_failures_stop_the_loop() {
        assert_eq!(
            decide(Failure::Engine, View::Page, RECOVERIES_PER_WINDOW + 1),
            Recovery::GiveUp
        );
        assert_eq!(
            decide(
                Failure::Renderer,
                View::Interface,
                RECOVERIES_PER_WINDOW + 1
            ),
            Recovery::RestartApplication
        );
    }

    #[test]
    fn only_recent_failures_are_counted() {
        let service = ProcessFailures::default();
        let start = Instant::now();
        assert_eq!(service.count("a", start), 1);
        assert_eq!(service.count("a", start + Duration::from_secs(1)), 2);
        assert_eq!(service.count("b", start), 1);
        assert_eq!(
            service.count("a", start + WINDOW + Duration::from_secs(2)),
            1
        );
    }

    #[test]
    fn views_are_told_apart_by_their_label() {
        assert_eq!(view_of("main"), View::Interface);
        assert_eq!(view_of("window-2"), View::Interface);
        assert_eq!(view_of("content-webview-tab-1"), View::Page);
        assert_eq!(view_of("workspace-switcher-webview"), View::Panel);
    }
}
