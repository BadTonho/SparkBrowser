//! Downloads started by WebKitGTK. The engine cannot pause or resume a transfer, so those stay
//! unavailable; the downloads list shows what is received and can stop it.
//!
//! Spark listens to the web context itself instead of using Tauri's download handler. The window
//! library connects to every web view a default handler that accepts the file straight into the
//! Downloads folder, and views of one data folder share a context: the first handler connected (the
//! interface's default one) answered, so Spark's was never asked and none of its checks ran.
use super::{manager::DownloadManager, native_fallback as rules};
use crate::isolate::{MainThread as _, PlatformAccess as _};
use crate::sync::Mutex;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use webkit2gtk::{
    glib::{self, object::Cast, object::ObjectExt, translate::ToGlibPtr},
    DownloadExt, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, URIRequestExt, URIResponseExt, WebContextExt, WebViewExt,
};

static CANCELLED: std::sync::LazyLock<Mutex<HashSet<String>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashSet::new()));

/// One download between the engine announcing it and finishing it. Interface thread only.
#[derive(Default)]
struct Transfer {
    engine: Option<webkit2gtk::Download>,
    /// Set once Spark accepted it and told the engine where to write.
    accepted: Option<rules::Pending>,
}

thread_local! {
    static CONTEXTS: RefCell<Vec<webkit2gtk::WebContext>> = const { RefCell::new(Vec::new()) };
    /// The tab each page view belongs to.
    static VIEWS: RefCell<Vec<(glib::WeakRef<webkit2gtk::WebView>, String)>> = const { RefCell::new(Vec::new()) };
    static TRANSFERS: RefCell<HashMap<u64, Transfer>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// True once when the task was cancelled by the user rather than interrupted.
pub fn take_cancelled(id: &str) -> bool {
    CANCELLED.lock().is_ok_and(|mut ids| ids.remove(id))
}

pub fn install(app: &AppHandle, view: &tauri::Webview, tab_id: &str) -> Result<(), String> {
    let app = app.clone();
    let tab_id = tab_id.to_owned();
    view.with_webview_isolated(move |platform| {
        let webview = platform.inner();
        download_what_cannot_be_shown(&webview);
        VIEWS.with(|views| {
            let mut views = views.borrow_mut();
            views.retain(|(view, _)| view.upgrade().is_some());
            views.push((webview.downgrade(), tab_id));
        });
        let Some(context) = webview.context() else {
            crate::error_log::warn("downloads::install: the page has no web context");
            return;
        };
        // Pages that share a data directory share one context; connect it once.
        if CONTEXTS.with(|known| known.borrow().contains(&context)) {
            return;
        }
        CONTEXTS.with(|known| known.borrow_mut().push(context.clone()));
        disconnect_other_handlers(&context);
        context.connect_download_started(move |_, download| {
            // A download Spark failed to take over must not fall back to the Downloads folder.
            if crate::isolate::run(|| begin(&app, download)).is_none() {
                download.cancel();
            }
        });
    })
    .map_err(|e| e.to_string())
}

/// Removes the handlers already listening for downloads on `context`. Those connected later run
/// after Spark's, which answers first, so they are never asked for a destination.
fn disconnect_other_handlers(context: &webkit2gtk::WebContext) {
    use glib::{gobject_ffi, types::StaticType};
    let object: *mut webkit2gtk::ffi::WebKitWebContext = context.to_glib_none().0;
    // SAFETY: the object is alive while borrowed, and only its "download-started" handlers go.
    unsafe {
        let signal = gobject_ffi::g_signal_lookup(
            c"download-started".as_ptr(),
            glib::translate::IntoGlib::into_glib(webkit2gtk::WebContext::static_type()),
        );
        if signal == 0 {
            crate::error_log::warn("downloads::install: the engine has no download signal");
            return;
        }
        gobject_ffi::g_signal_handlers_disconnect_matched(
            object.cast(),
            gobject_ffi::G_SIGNAL_MATCH_ID,
            signal,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
}

/// WebKit ignores, without a word, a response it cannot show: unless asked here, a file link may
/// download nothing. A file the server sends as an attachment is downloaded too.
fn download_what_cannot_be_shown(webview: &webkit2gtk::WebView) {
    webview.connect_decide_policy(|_, decision, kind| {
        if kind != PolicyDecisionType::Response {
            return false;
        }
        let Some(answer) = decision.downcast_ref::<ResponsePolicyDecision>() else {
            return false;
        };
        let disposition = answer
            .response()
            .and_then(|response| response.http_headers())
            .and_then(|headers| headers.one("Content-Disposition"));
        let download =
            !answer.is_mime_type_supported() || disposition.is_some_and(|v| is_attachment(&v));
        if download {
            decision.download();
        }
        download
    });
}

fn is_attachment(disposition: &str) -> bool {
    disposition
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
}

/// The tab that asked for `download`; a page window with no tab of its own counts for the active one.
fn tab_of(app: &AppHandle, download: &webkit2gtk::Download) -> String {
    let source = download.web_view();
    let known = source.and_then(|source| {
        VIEWS.with(|views| {
            views
                .borrow()
                .iter()
                .find(|(view, _)| view.upgrade().as_ref() == Some(&source))
                .map(|(_, tab)| tab.clone())
        })
    });
    known.unwrap_or_else(|| {
        app.state::<crate::state::browser_state::BrowserState>()
            .active_tab_ids()
            .into_iter()
            .next()
            .unwrap_or_default()
    })
}

/// Takes over a download: nothing is written until Spark names the destination.
fn begin(app: &AppHandle, download: &webkit2gtk::Download) {
    let key = NEXT.with(|next| {
        next.set(next.get() + 1);
        next.get()
    });
    TRANSFERS.with(|all| {
        all.borrow_mut().insert(
            key,
            Transfer {
                engine: Some(download.clone()),
                accepted: None,
            },
        )
    });
    let failed = Rc::new(Cell::new(false));
    let on_failed = failed.clone();
    download.connect_failed(move |_, _| on_failed.set(true));
    download.connect_finished(move |_| {
        let transfer = TRANSFERS.with(|all| all.borrow_mut().remove(&key));
        if let Some(pending) = transfer.and_then(|transfer| transfer.accepted) {
            crate::isolate::run(|| pending.finish(!failed.get()));
        }
    });
    let app = app.clone();
    download.connect_decide_destination(move |download, suggested| {
        let started = crate::isolate::run(|| decide(&app, download, key, suggested));
        if started.is_none() {
            download.cancel();
        }
        // Answered: no other handler may pick a destination.
        true
    });
}

/// Screens the download, asks where to save it without holding the interface thread (WebKit waits
/// for the destination) and then lets the engine write into Spark's partial file.
fn decide(app: &AppHandle, download: &webkit2gtk::Download, key: u64, suggested: &str) {
    let tab_id = tab_of(app, download);
    let url = download
        .request()
        .and_then(|request| request.uri())
        .and_then(|uri| tauri::Url::parse(&uri).ok());
    let risky = super::security::risky_name(suggested);
    let suggested = suggested.to_owned();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let chosen = async {
            let url = url.ok_or("downloads.invalid_target")?;
            rules::screen(&app, &tab_id, &url)?;
            let name = super::transfer::suggested_name(&suggested, &url);
            let state = app.state::<crate::state::browser_state::BrowserState>();
            let target =
                crate::commands::downloads::choose_target(&app, &state, name.clone()).await?;
            Ok::<_, String>(target.map(|target| (url, name, target)))
        }
        .await;
        let main = app.clone();
        let handled = main.clone().run_on_main_thread_isolated(move || {
            let engine = TRANSFERS.with(|all| {
                all.borrow()
                    .get(&key)
                    .and_then(|transfer| transfer.engine.clone())
            });
            // The engine already gave up on it.
            let Some(engine) = engine else {
                return;
            };
            let accepted = chosen.and_then(|chosen| {
                chosen
                    .map(|(url, name, target)| {
                        rules::register(&main, &tab_id, &url, name, target, risky)
                    })
                    .transpose()
            });
            match accepted {
                Ok(Some(pending)) => start(&main, &engine, key, pending),
                // The person closed the save dialog.
                Ok(None) => engine.cancel(),
                Err(error) => {
                    engine.cancel();
                    crate::error_log::ignored(crate::security::emit_shell(
                        &main,
                        "browser-error",
                        error,
                    ));
                }
            }
        });
        crate::error_log::ignored(handled);
    });
}

fn start(app: &AppHandle, engine: &webkit2gtk::Download, key: u64, pending: rules::Pending) {
    let id = pending.id.clone();
    let Some(destination) = pending.path.to_str().map(str::to_owned) else {
        engine.cancel();
        return;
    };
    TRANSFERS.with(|all| {
        if let Some(transfer) = all.borrow_mut().get_mut(&key) {
            transfer.accepted = Some(pending);
        }
    });
    app.state::<DownloadManager>()
        .native_capability(app, &id, true, false);
    let progress_app = app.clone();
    let last = RefCell::new(Instant::now() - Duration::from_secs(1));
    engine.connect_received_data(move |download, _| {
        if last.borrow().elapsed() < Duration::from_millis(250) {
            return;
        }
        *last.borrow_mut() = Instant::now();
        let received = download.received_data_length();
        let total = download
            .response()
            .map(|response| response.content_length())
            .filter(|length| *length > 0);
        progress_app
            .state::<DownloadManager>()
            .update(&progress_app, &id, |task| {
                task.received = received;
                task.total = total;
            });
    });
    engine.set_destination(&destination);
}

/// Stops a running download. Returns false when this engine is not transferring `id`.
pub fn cancel(app: &AppHandle, id: &str) -> bool {
    let engine = TRANSFERS.with(|all| {
        all.borrow()
            .values()
            .find(|transfer| transfer.accepted.as_ref().is_some_and(|p| p.id == id))
            .and_then(|transfer| transfer.engine.clone())
    });
    let Some(engine) = engine else {
        return false;
    };
    if let Ok(mut ids) = CANCELLED.lock() {
        ids.insert(id.to_owned());
    }
    engine.cancel();
    let _ = app;
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_attachment_disposition_asks_for_a_download() {
        assert!(super::is_attachment("attachment"));
        assert!(super::is_attachment(" Attachment ; filename=\"a.txt\""));
        assert!(!super::is_attachment("inline; filename=attachment.pdf"));
        assert!(!super::is_attachment(""));
    }
}
