//! Keeps a panic inside the feature where it happened. A panic that unwinds out of anything the
//! interface thread runs (a command, a task, a callback of the web engine) ends the whole
//! application, so each of those entry points goes through a barrier here. The panic itself is
//! already in the error log (see `error_log`); the barrier adds where it was stopped, and answers
//! with the safe choice: nothing happens, a request is refused, an error is returned.
//!
//! Code must not call the unprotected versions: `tests/isolation.test.mjs` checks it.
use std::panic::{catch_unwind, AssertUnwindSafe, Location};
use tauri::{webview::DownloadEvent, AppHandle, Url, Webview, WebviewWindow, Window};

/// Runs `work`; `None` when it panicked.
#[track_caller]
pub fn run<T>(work: impl FnOnce() -> T) -> Option<T> {
    contain(Location::caller(), work)
}

fn contain<T>(place: &'static Location<'static>, work: impl FnOnce() -> T) -> Option<T> {
    // Locks recover from a panic (`crate::sync`), so carrying on does not meet broken ones.
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(value) => Some(value),
        Err(_) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "panic",
                &format!(
                    "An internal error was contained at {}:{}; Spark keeps running",
                    place.file(),
                    place.line()
                ),
                "",
            );
            None
        }
    }
}

/// `run_on_main_thread` that cannot take the application down.
pub trait MainThread {
    fn run_on_main_thread_isolated<F: FnOnce() + Send + 'static>(
        &self,
        work: F,
    ) -> tauri::Result<()>;
}

macro_rules! main_thread {
    ($($kind:ty),*) => {$(
        impl MainThread for $kind {
            #[track_caller]
            fn run_on_main_thread_isolated<F: FnOnce() + Send + 'static>(
                &self,
                work: F,
            ) -> tauri::Result<()> {
                let place = Location::caller();
                self.run_on_main_thread(move || {
                    contain(place, work);
                })
            }
        }
    )*};
}
main_thread!(AppHandle, Webview, WebviewWindow, Window);

/// `with_webview` that cannot take the application down. A caller waiting for an answer on a
/// channel finds it closed.
pub trait PlatformAccess {
    fn with_webview_isolated<F>(&self, work: F) -> tauri::Result<()>
    where
        F: FnOnce(tauri::webview::PlatformWebview) + Send + 'static;
}

macro_rules! platform_access {
    ($($kind:ty),*) => {$(
        impl PlatformAccess for $kind {
            #[track_caller]
            fn with_webview_isolated<F>(&self, work: F) -> tauri::Result<()>
            where
                F: FnOnce(tauri::webview::PlatformWebview) + Send + 'static,
            {
                let place = Location::caller();
                self.with_webview(move |platform| {
                    contain(place, move || work(platform));
                })
            }
        }
    )*};
}
platform_access!(Webview, WebviewWindow);

/// Callbacks of the Windows web engine: they cross a COM boundary, where unwinding aborts.
#[cfg(windows)]
pub mod com {
    use super::{contain, Location};

    // Each barrier takes the boxed closure the engine expects, so its parameter types are inferred.
    type Handler<A, B> = Box<dyn FnMut(A, B) -> windows_core::Result<()>>;
    type Completion<A, B> = Box<dyn FnOnce(A, B) -> windows_core::Result<()>>;
    type Finish<A> = Box<dyn FnOnce(A) -> windows_core::Result<()>>;

    /// An event with its sender and arguments.
    #[track_caller]
    pub fn event<A: 'static, B: 'static>(mut handler: Handler<A, B>) -> Handler<A, B> {
        let place = Location::caller();
        Box::new(move |a, b| contain(place, || handler(a, b)).unwrap_or(Ok(())))
    }

    /// The completion of an operation that answers with a status and a result.
    #[track_caller]
    pub fn completed<A: 'static, B: 'static>(handler: Completion<A, B>) -> Completion<A, B> {
        let place = Location::caller();
        Box::new(move |a, b| contain(place, move || handler(a, b)).unwrap_or(Ok(())))
    }

    /// The completion of an operation that answers with a status only.
    #[track_caller]
    pub fn finished<A: 'static>(handler: Finish<A>) -> Finish<A> {
        let place = Location::caller();
        Box::new(move |a| contain(place, move || handler(a)).unwrap_or(Ok(())))
    }
}

/// A navigation guard. One that fails refuses the address.
#[track_caller]
pub fn navigation(
    guard: impl Fn(&Url) -> bool + Send + 'static,
) -> impl Fn(&Url) -> bool + Send + 'static {
    let place = Location::caller();
    move |url| contain(place, || guard(url)).unwrap_or(false)
}

/// A decision about a download. One that fails says no.
// The event is named in the signature because it borrows: the engine requires a guard that accepts it
// with any lifetime, which a generic second argument cannot express (only non-Windows builds use it).
#[track_caller]
pub fn refusal<A>(
    guard: impl Fn(A, DownloadEvent<'_>) -> bool + Send + Sync + 'static,
) -> impl Fn(A, DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    let place = Location::caller();
    move |a, event: DownloadEvent<'_>| contain(place, || guard(a, event)).unwrap_or(false)
}

/// A new-window request. One that fails opens nothing.
#[track_caller]
pub fn new_window(
    handler: impl Fn(Url, tauri::webview::NewWindowFeatures) -> tauri::webview::NewWindowResponse<tauri::Wry>
        + Send
        + Sync
        + 'static,
) -> impl Fn(Url, tauri::webview::NewWindowFeatures) -> tauri::webview::NewWindowResponse<tauri::Wry>
       + Send
       + Sync
       + 'static {
    let place = Location::caller();
    move |url, features| {
        contain(place, || handler(url, features)).unwrap_or(tauri::webview::NewWindowResponse::Deny)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_stops_at_the_barrier_and_gives_the_safe_answer() {
        assert_eq!(run(|| 7), Some(7));
        assert_eq!(run(|| -> u8 { panic!("expected by the test") }), None);
        let url = Url::parse("https://example.com").unwrap();
        assert!(!navigation(|_| panic!("expected by the test"))(&url));
        assert!(navigation(|_| true)(&url));
        let finished = || DownloadEvent::Finished {
            url: url.clone(),
            path: None,
            success: true,
        };
        assert!(!refusal(|_: u8, _: DownloadEvent<'_>| -> bool {
            panic!("expected by the test")
        })(1, finished()));
        assert!(refusal(|a: u8, _: DownloadEvent<'_>| a == 1)(1, finished()));
    }

    /// What the engine asks of a download handler. Checked on every platform, so the one that does not
    /// use the guard still catches a signature that only fails to compile elsewhere.
    #[test]
    fn the_download_guard_accepts_an_event_of_any_lifetime() {
        fn engine<F: Fn(Webview, DownloadEvent<'_>) -> bool + Send + Sync + 'static>(_: &F) {}
        engine(&refusal(|_: Webview, _: DownloadEvent<'_>| true));
    }

    #[cfg(windows)]
    #[test]
    fn engine_callbacks_report_success_after_a_contained_panic() {
        let mut event = com::event(Box::new(|_: u8, _: u8| panic!("expected by the test")));
        assert!(event(1, 2).is_ok());
        assert!(event(1, 2).is_ok(), "the handler can be called again");
        assert!(com::finished(Box::new(|_: u8| panic!("expected by the test")))(1).is_ok());
    }
}
