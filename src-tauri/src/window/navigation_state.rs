use crate::isolate::PlatformAccess as _;
use crate::state::{browser_state::BrowserState, document_observations::DocumentObservation};
use tauri::{AppHandle, Manager};

pub(crate) fn is_current_generation(app: &AppHandle, label: &str, token: &str) -> bool {
    app.state::<BrowserState>()
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .map(|tokens| tokens.get(label).map(String::as_str) == Some(token))
        .unwrap_or(false)
}

/// Generation checks discard callbacks from closed/recreated WebViews.
pub(super) fn update_navigation(
    app: &AppHandle,
    tab_id: &str,
    label: &str,
    token: &str,
    update: impl FnOnce(&mut DocumentObservation),
) {
    let state = app.state::<BrowserState>();
    if !state
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .map(|tokens| tokens.get(label).map(String::as_str) == Some(token))
        .unwrap_or(false)
    {
        return;
    }
    if let Ok(Some(payload)) = state.observe_document(tab_id, update) {
        crate::error_log::ignored(crate::security::emit_shell_for_tab(
            app,
            tab_id,
            "tab-navigation-updated",
            payload,
        ));
    }
}

#[cfg(target_os = "linux")]
pub(super) fn install_native_navigation(
    app: &AppHandle,
    view: &tauri::Webview,
    tab_id: &str,
    token: &str,
) -> Result<(), String> {
    let app = app.clone();
    let tab_id = tab_id.to_owned();
    let label = view.label().to_owned();
    let token = token.to_owned();
    view.with_webview_isolated(move |platform| {
        use gtk::glib::ObjectExt;
        use webkit2gtk::WebViewExt;
        let webview = platform.inner();
        // Same-document navigations (pushState, hash changes) only surface as a URI change.
        let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
        webview.connect_uri_notify(move |webview| {
            crate::isolate::run(|| {
                let url = webview
                    .uri()
                    .and_then(|uri| url::Url::parse(uri.as_str()).ok())
                    .and_then(|url| super::new_tab::logical_url(&a, &url));
                if let Some(url) = url {
                    update_navigation(&a, &t, &l, &secret, |tab| tab.url = url);
                }
            });
        });
        let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
        let report_history = move |webview: &webkit2gtk::WebView| {
            let (back, forward) = (webview.can_go_back(), webview.can_go_forward());
            update_navigation(&a, &t, &l, &secret, |tab| {
                tab.navigation.can_go_back = Some(back);
                tab.navigation.can_go_forward = Some(forward);
            });
        };
        let report = std::rc::Rc::new(report_history);
        if let Some(list) = webview.back_forward_list() {
            let (report, webview) = (report.clone(), webview.clone());
            list.connect_local("changed", false, move |_| {
                crate::isolate::run(|| report(&webview));
                None
            });
        }
        let report_loaded = report.clone();
        let (a, t) = (app.clone(), tab_id.clone());
        webview.connect_load_changed(move |webview, event| {
            crate::isolate::run(|| {
                if event == webkit2gtk::LoadEvent::Committed {
                    report_loaded(webview);
                }
                if event == webkit2gtk::LoadEvent::Finished {
                    if let Some(url) = webview
                        .uri()
                        .and_then(|uri| url::Url::parse(uri.as_str()).ok())
                    {
                        crate::privacy::https_only::navigation_succeeded(&a, &t, &url);
                    }
                }
            });
        });
        let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
        webview.connect_load_failed(move |_, _, uri, error| {
            crate::isolate::run(|| {
                // A navigation the browser itself cancelled (an HTTP address replaced by its HTTPS form) is not a failure.
                if !error.matches(webkit2gtk::NetworkError::Cancelled) {
                    crate::privacy::https_only::navigation_failed(&a, &t);
                }
                let message = format!("Navigation failed ({}: {})", uri, error);
                update_navigation(&a, &t, &l, &secret, |tab| {
                    tab.navigation.loading = false;
                    tab.navigation.error = Some(message);
                });
            });
            false
        });
    })
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
pub(super) fn install_native_navigation(
    app: &AppHandle,
    view: &tauri::Webview,
    tab_id: &str,
    token: &str,
) -> Result<(), String> {
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };
    use webview2_com::{
        CoTaskMemPWSTR, HistoryChangedEventHandler, NavigationCompletedEventHandler,
        NavigationStartingEventHandler, SourceChangedEventHandler,
    };
    let app = app.clone();
    let tab_id = tab_id.to_owned();
    let label = view.label().to_owned();
    let token = token.to_owned();
    view.with_webview_isolated(move |platform| {
        let result = (|| {
            let core = unsafe { platform.controller().CoreWebView2()? };
            let mut registration = 0;
            let current = Arc::new(AtomicU64::new(0));
            let starting_id = current.clone();
            let starting = NavigationStartingEventHandler::create(crate::isolate::com::event(
                Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut uri = Default::default();
                        unsafe {
                            args.Uri(&mut uri)?;
                        }
                        if url::Url::parse(&CoTaskMemPWSTR::from(uri).to_string())
                            .is_ok_and(|u| u.scheme() == "spark-internal")
                        {
                            return Ok(());
                        }
                        let mut id = 0;
                        unsafe {
                            args.NavigationId(&mut id)?;
                        }
                        starting_id.store(id, Ordering::SeqCst);
                    }
                    Ok(())
                }),
            ));
            let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
            let history = HistoryChangedEventHandler::create(crate::isolate::com::event(Box::new(
                move |sender, _| {
                    if let Some(core) = sender {
                        let mut back = Default::default();
                        let mut forward = Default::default();
                        unsafe {
                            core.CanGoBack(&mut back)?;
                            core.CanGoForward(&mut forward)?;
                        }
                        update_navigation(&a, &t, &l, &secret, |tab| {
                            tab.navigation.can_go_back = Some(back.as_bool());
                            tab.navigation.can_go_forward = Some(forward.as_bool());
                        });
                    }
                    Ok(())
                },
            )));
            let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
            let source = SourceChangedEventHandler::create(crate::isolate::com::event(Box::new(
                move |sender, _| {
                    if let Some(core) = sender {
                        let mut value = Default::default();
                        unsafe {
                            core.Source(&mut value)?;
                        }
                        let url = CoTaskMemPWSTR::from(value).to_string();
                        if let Some(url) = url::Url::parse(&url)
                            .ok()
                            .and_then(|url| super::new_tab::logical_url(&a, &url))
                        {
                            update_navigation(&a, &t, &l, &secret, |tab| tab.url = url);
                        }
                    }
                    Ok(())
                },
            )));
            let (a, t, l, secret) = (app.clone(), tab_id.clone(), label.clone(), token.clone());
            let completed = NavigationCompletedEventHandler::create(crate::isolate::com::event(
                Box::new(move |sender, args| {
                    if let Some(args) = args {
                        let mut id = 0;
                        let mut success = Default::default();
                        let mut status = Default::default();
                        unsafe {
                            args.NavigationId(&mut id)?;
                            args.IsSuccess(&mut success)?;
                            args.WebErrorStatus(&mut status)?;
                        }
                        let latest = current.load(Ordering::SeqCst);
                        // 14 is OPERATION_CANCELED: an HTTP address replaced by its HTTPS form is not a failure.
                        if latest != 0 && latest == id && (success.as_bool() || status.0 != 14) {
                            if success.as_bool() {
                                let mut value = Default::default();
                                if let Some(core) = &sender {
                                    unsafe {
                                        core.Source(&mut value)?;
                                    }
                                    if let Ok(finished) =
                                        url::Url::parse(&CoTaskMemPWSTR::from(value).to_string())
                                    {
                                        crate::privacy::https_only::navigation_succeeded(
                                            &a, &t, &finished,
                                        );
                                    }
                                }
                            } else {
                                crate::privacy::https_only::navigation_failed(&a, &t);
                            }
                            update_navigation(&a, &t, &l, &secret, |tab| {
                                tab.navigation.loading = false;
                                tab.navigation.error = (!success.as_bool()).then(|| {
                                    format!("Navigation failed (WebView2 status {})", status.0)
                                });
                            });
                        }
                    }
                    Ok(())
                }),
            ));
            unsafe {
                core.add_NavigationStarting(&starting, &mut registration)?;
                core.add_HistoryChanged(&history, &mut registration)?;
                core.add_SourceChanged(&source, &mut registration)?;
                core.add_NavigationCompleted(&completed, &mut registration)?;
            }
            Ok::<(), webview2_com::Error>(())
        })();
        if result.is_err() {
            crate::error_log::ignored(crate::security::emit_shell(
                &app,
                "browser-error",
                "Could not attach native navigation observers",
            ));
        }
    })
    .map_err(|e| e.to_string())
}

pub(super) fn with_page_events(
    webview_builder: tauri::webview::WebviewBuilder<tauri::Wry>,
    app: &AppHandle,
    tab_id: &str,
    label: &str,
    keyboard_bridge_token: &str,
) -> tauri::webview::WebviewBuilder<tauri::Wry> {
    let app_for_page_load = app.clone();
    let keyboard_token_for_load = keyboard_bridge_token.to_owned();
    let tab_for_load = tab_id.to_string();
    let label_for_load = label.to_owned();
    let webview_builder = webview_builder.on_page_load(move |webview, payload| {
        crate::isolate::run(|| {
            // Navigation-shaped messages are cancelled by on_navigation; they do
            // not replace the document or invalidate its authenticated session.
            if payload.url().scheme() == "spark-internal" {
                return;
            }
            if !super::navigation_state::is_current_generation(
                &app_for_page_load,
                &label_for_load,
                &keyboard_token_for_load,
            ) {
                return;
            }
            let started = payload.event() == tauri::webview::PageLoadEvent::Started;
            if started {
                super::new_tab::revoke(&app_for_page_load, &label_for_load);
                app_for_page_load
                    .state::<super::settings_tab::SettingsTabSessions>()
                    .revoke(&label_for_load);
                app_for_page_load
                    .state::<super::history_overlay::tab::HistoryTabSessions>()
                    .revoke(&label_for_load);
            }
            if super::new_tab::is_document(&app_for_page_load, payload.url())
                || super::settings_tab::is_document(&app_for_page_load, payload.url())
                || super::wallpaper_tab::is_document(&app_for_page_load, payload.url())
                || super::history_overlay::tab::is_document(&app_for_page_load, payload.url())
            {
                crate::error_log::ignored(webview.set_zoom(1.0));
            }
            update_navigation(
                &app_for_page_load,
                &tab_for_load,
                &label_for_load,
                &keyboard_token_for_load,
                |tab| {
                    tab.navigation.loading = started;
                    if started {
                        tab.navigation.error = None;
                        tab.activity.dirty_form = false;
                        tab.activity.document_media = false;
                        tab.activity.frame_media = false;
                        tab.activity.native_audio = false;
                        tab.activity.picture_in_picture = false;
                        tab.activity.refresh_media();
                    }
                    if let Some(url) =
                        super::new_tab::logical_url(&app_for_page_load, payload.url())
                    {
                        tab.url = url;
                        if super::new_tab::is_new_tab(&tab.url) {
                            tab.title = super::new_tab::title(&app_for_page_load);
                        } else if super::settings_tab::is_settings_url(&tab.url) {
                            tab.title = super::new_tab::settings_title(&app_for_page_load);
                        } else if super::wallpaper_tab::is_wallpaper_url(&tab.url) {
                            tab.title = super::new_tab::wallpaper_title(&app_for_page_load);
                        } else if super::history_overlay::tab::is_history_url(&tab.url) {
                            tab.title = super::new_tab::history_title(&app_for_page_load);
                        }
                    }
                },
            );
            if matches!(payload.url().scheme(), "http" | "https")
                && !super::new_tab::is_document(&app_for_page_load, payload.url())
                && !super::settings_tab::is_document(&app_for_page_load, payload.url())
                && !super::wallpaper_tab::is_document(&app_for_page_load, payload.url())
                && !super::history_overlay::tab::is_document(&app_for_page_load, payload.url())
            {
                crate::error_log::ignored(crate::zoom::apply(
                    &app_for_page_load,
                    &label_for_load,
                    payload.url().as_str(),
                ));
            }
            if started {
                return;
            }
            if super::settings_tab::is_document(&app_for_page_load, payload.url()) {
                crate::error_log::ignored(crate::security::emit_shell_for_tab(
                    &app_for_page_load,
                    &tab_for_load,
                    "settings-tab-loaded",
                    tab_for_load.clone(),
                ));
            }
            if super::history_overlay::tab::is_document(&app_for_page_load, payload.url()) {
                crate::error_log::ignored(crate::security::emit_shell_for_tab(
                    &app_for_page_load,
                    &tab_for_load,
                    "history-tab-loaded",
                    tab_for_load.clone(),
                ));
            }
            let Some(state) = app_for_page_load.try_state::<BrowserState>() else {
                return;
            };
            crate::privacy::auto_skip::loaded(&webview, &state, &keyboard_token_for_load);
            crate::privacy::forced_dark::loaded(&webview, &state, &keyboard_token_for_load);
            #[cfg(windows)]
            super::caret_browsing::loaded(&webview, &state, &keyboard_token_for_load);
            crate::privacy::cosmetic::loaded(&webview, &state, payload.url().as_str());
            let (title, is_ephemeral) = state
                .session()
                .tabs()
                .lock()
                .ok()
                .and_then(|tabs| {
                    tabs.iter()
                        .find(|tab| tab.id == tab_for_load)
                        .map(|tab| (tab.title.clone(), tab.is_ephemeral))
                })
                .unwrap_or_default();
            if super::new_tab::is_document(&app_for_page_load, payload.url())
                || super::settings_tab::is_document(&app_for_page_load, payload.url())
                || super::wallpaper_tab::is_document(&app_for_page_load, payload.url())
                || super::history_overlay::tab::is_document(&app_for_page_load, payload.url())
            {
                if let Some(writer) = app_for_page_load
                    .try_state::<crate::database::navigation_writer::NavigationWriter>(
                ) {
                    if writer.session().is_err() {
                        crate::error_log::ignored(crate::security::emit_shell(
                            &app_for_page_load,
                            "browser-error",
                            "Session persistence queue is unavailable",
                        ));
                    }
                }
            } else if matches!(payload.url().scheme(), "http" | "https")
                && !super::new_tab::is_document(&app_for_page_load, payload.url())
                && !super::settings_tab::is_document(&app_for_page_load, payload.url())
                && !super::wallpaper_tab::is_document(&app_for_page_load, payload.url())
                && !super::history_overlay::tab::is_document(&app_for_page_load, payload.url())
                && !is_ephemeral
            {
                if let Some(writer) = app_for_page_load
                    .try_state::<crate::database::navigation_writer::NavigationWriter>(
                ) {
                    if writer.visit(title, payload.url().to_string()).is_err() {
                        crate::error_log::ignored(crate::security::emit_shell(
                            &app_for_page_load,
                            "browser-error",
                            "Navigation persistence queue is unavailable",
                        ));
                    }
                }
            }
            let Ok(shortcuts) = state.policies().keyboard_shortcuts().lock() else {
                return;
            };
            if let Ok(serialized) = serde_json::to_string(&*shortcuts) {
                crate::error_log::ignored(webview.eval(format!(
                    "window.__sparkSetKeyboardShortcuts?.(\"{}\", {serialized});",
                    crate::security::bridge::channel_token(
                        &keyboard_token_for_load,
                        crate::security::bridge::KEYBOARD_CHANNEL,
                    )
                )));
            }
        });
    });

    let (title_app, title_tab, title_label, title_token) = (
        app.clone(),
        tab_id.to_string(),
        label.to_owned(),
        keyboard_bridge_token.to_owned(),
    );
    let webview_builder = webview_builder.on_document_title_changed(move |_, title| {
        crate::isolate::run(|| {
            if !super::navigation_state::is_current_generation(
                &title_app,
                &title_label,
                &title_token,
            ) {
                return;
            }
            update_navigation(&title_app, &title_tab, &title_label, &title_token, |tab| {
                if !title.trim().is_empty() {
                    tab.title = title.chars().take(512).collect();
                }
            });
            // Copied out so no lock is held while the writer is asked.
            let page = title_app
                .state::<BrowserState>()
                .session()
                .tabs()
                .lock()
                .ok()
                .and_then(|tabs| {
                    tabs.iter()
                        .find(|tab| tab.id == title_tab)
                        .map(|tab| (tab.url.clone(), tab.title.clone(), tab.is_ephemeral))
                });
            if let Some(writer) =
                title_app.try_state::<crate::database::navigation_writer::NavigationWriter>()
            {
                // The page may have finished loading before its title arrived (WebKitGTK), so the
                // visit already in the history takes the title too.
                if let Some((url, page_title, false)) = page {
                    if url.starts_with("http://") || url.starts_with("https://") {
                        crate::error_log::ignored(writer.title(page_title, url));
                    }
                }
                if writer.session().is_err() {
                    crate::error_log::ignored(crate::security::emit_shell(
                        &title_app,
                        "browser-error",
                        "Session persistence queue is unavailable",
                    ));
                }
            }
        });
    });

    webview_builder
}
