use crate::isolate::PlatformAccess as _;
use gtk::glib::{prelude::*, SendWeakRef};
use tauri::{AppHandle, Url, Webview};
use tauri_runtime::webview::{NewWindowFeatures, NewWindowOpener};
use webkit2gtk::{NavigationType, URIRequestExt, WebViewExt};

pub(in crate::window) fn install(
    app: &AppHandle,
    view: &Webview,
    tab: &str,
    token: &str,
) -> Result<(), String> {
    let (app, tab, token) = (app.clone(), tab.to_owned(), token.to_owned());
    view.with_webview_isolated(move |platform| {
        platform.inner().connect_create(move |opener, action| {
            crate::isolate::run(|| {
                let raw = action.request()?.uri().unwrap_or_default();
                let url = Url::parse(if raw.is_empty() {
                    "about:blank"
                } else {
                    raw.as_str()
                })
                .ok()?;
                let features = NewWindowFeatures::new(
                    None,
                    None,
                    NewWindowOpener {
                        webview: opener.clone(),
                    },
                );
                let window = super::open(
                    &app,
                    &tab,
                    &token,
                    url,
                    features,
                    action.is_user_gesture(),
                    action.navigation_type() == NavigationType::LinkClicked,
                )?;
                let host = window.clone();
                let (send, receive) = std::sync::mpsc::channel();
                let result = window.with_webview_isolated(move |p| {
                    let view = p.inner();
                    if host.label().starts_with("site-popup-") {
                        view.connect_close(move |_| {
                            crate::isolate::run(|| {
                                crate::error_log::ignored(host.destroy());
                            });
                        });
                    }
                    crate::error_log::ignored(send.send(SendWeakRef::from(view.downgrade())));
                });
                if let Err(error) = result {
                    crate::error_log::warn(&format!("Could not attach WebKit popup: {error}"));
                    crate::error_log::ignored(window.destroy());
                    return None;
                }
                receive.try_recv().ok()?.upgrade().map(|view| view.upcast())
            })
            .flatten()
        });
    })
    .map_err(|e| e.to_string())
}
