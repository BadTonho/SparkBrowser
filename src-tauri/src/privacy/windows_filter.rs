//! WebView2 network-request interception for content WebViews.
use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Webview};
use webview2_com::{
    CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
    WebResourceRequestedEventHandler,
};
use windows_core::{w, Interface, HSTRING, PWSTR};

pub fn install(app: &AppHandle, view: &Webview) -> Result<(), String> {
    let app = app.clone();
    let error_app = app.clone();
    view.with_webview_isolated(move |platform| unsafe {
        let result = (|| -> windows_core::Result<()> {
            let core = platform.controller().CoreWebView2()?;
            for pattern in ["http://*", "https://*"] {
                let filter = HSTRING::from(pattern);
                if let Ok(newer) = core.cast::<ICoreWebView2_22>() {
                    newer.AddWebResourceRequestedFilterWithRequestSourceKinds(
                        &filter,
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    )?;
                } else {
                    core.AddWebResourceRequestedFilter(
                        &filter,
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    )?;
                }
            }
            // NavigationStarting is emitted only for the top-level WebView. Correlate
            // its destination with one document request; never replay a request.
            let pending = Arc::new(Mutex::new(None::<String>));
            let navigation = Arc::clone(&pending);
            let nav_app = app.clone();
            let mut navigation_token = 0;
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(crate::isolate::com::event(Box::new(move |sender, args| {
                    if let Some(args) = args {
                        let mut value = PWSTR::null();
                        args.Uri(&mut value)?;
                        let raw = CoTaskMemPWSTR::from(value).to_string();
                        if let Ok(mut slot) = navigation.lock() {
                            *slot = canonical_request_url(&raw);
                        }
                        if let Some(sender) = sender {
                            let state = nav_app.state::<crate::state::browser_state::BrowserState>();
                            let shield = state
                                .policies()
                                .shield_enabled()
                                .lock()
                                .map(|enabled| *enabled)
                                .unwrap_or(false);
                            let block_scripts = shield
                                && url::Url::parse(&raw).ok().is_some_and(|parsed| {
                                    state
                                        .policies()
                                        .site_protections()
                                        .lock()
                                        .ok()
                                        .is_some_and(|map| {
                                            let rule = map.get_for_url(&parsed);
                                            rule.shields_up && rule.block_scripts
                                        })
                                });
                            if let Ok(settings) = sender.Settings() {
                                crate::error_log::ignored(
                                    settings.SetIsScriptEnabled(!block_scripts),
                                );
                            }
                        }
                    }
                    Ok(())
                }))),
                &mut navigation_token,
            )?;
            let env = platform.environment();
            let filter_lists = app
                .state::<Arc<super::filter_lists::FilterLists>>()
                .inner()
                .clone();
            let mut token = 0;
            core.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(crate::isolate::com::event(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else {
                        return Ok(());
                    };
                    let state = app.state::<crate::state::browser_state::BrowserState>();
                    let request = args.Request()?;
                    let mut value = PWSTR::null();
                    request.Uri(&mut value)?;
                    let mut url = CoTaskMemPWSTR::from(value).to_string();
                    let mut value = PWSTR::null();
                    request.Method(&mut value)?;
                    let method = CoTaskMemPWSTR::from(value).to_string();
                    let mut value = PWSTR::null();
                    sender.Source(&mut value)?;
                    let source = CoTaskMemPWSTR::from(value).to_string();
                    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut context)?;
                    // Parse the request URL once and reuse it for navigation matching,
                    // tracking-parameter cleanup, and shield policy checks.
                    let mut target = url::Url::parse(&url).ok();
                    let top_document = context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
                        && pending.lock().ok().is_some_and(|mut slot| {
                            if slot.is_some()
                                && slot.as_ref() == canonical_parsed_url(target.as_ref()).as_ref()
                            {
                                *slot = None;
                                true
                            } else {
                                false
                            }
                        });
                    if top_document && method.eq_ignore_ascii_case("GET") {
                        if let (Some(parsed), Ok(settings)) = (
                            target.as_ref(),
                            state.policies().tracking_settings().lock(),
                        ) {
                            let cleaned = super::tracking_parameters::clean(parsed, &settings);
                            if &cleaned != parsed {
                                request.SetUri(&HSTRING::from(cleaned.as_str()))?;
                                url = cleaned.to_string();
                                target = Some(cleaned);
                            }
                        }
                    }
                    let kind = match context {
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
                        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                        _ => "other",
                    };
                    let source = if top_document {
                        url.as_str()
                    } else if source.starts_with("http") {
                        source.as_str()
                    } else {
                        url.as_str()
                    };
                    let owner = if source == url.as_str() {
                        target.clone()
                    } else {
                        url::Url::parse(source).ok()
                    };
                    let shield = state
                        .policies()
                        .shield_enabled()
                        .lock()
                        .map(|enabled| *enabled)
                        .unwrap_or(false);
                    let protected = || {
                        state
                            .policies()
                            .shield_settings()
                            .lock()
                            .map_or(true, |settings| {
                                super::adblock_engine::url_is_protected(&settings, owner.as_ref())
                                    && super::adblock_engine::url_is_protected(
                                        &settings,
                                        target.as_ref(),
                                    )
                            })
                    };
                    let site_rule = owner
                        .as_ref()
                        .or(target.as_ref())
                        .and_then(|u| {
                            state
                                .policies()
                                .site_protections()
                                .lock()
                                .ok()
                                .map(|map| map.get_for_url(u))
                        })
                        .unwrap_or_default();
                    let owner_host = owner
                        .as_ref()
                        .or(target.as_ref())
                        .and_then(|u| u.host_str())
                        .unwrap_or("");
                    let site_active = shield && site_rule.shields_up && protected();
                    let block_script_req = site_active && site_rule.block_scripts && kind == "script";
                    let block_tracker_req = site_active
                        && site_rule.block_trackers
                        && filter_lists.blocks(&url, source, kind, &method);
                    if block_script_req || block_tracker_req {
                        let response = env.CreateWebResourceResponse(
                            None,
                            403,
                            w!("Blocked"),
                            w!("Cache-Control: no-store\r\n"),
                        )?;
                        args.SetResponse(&response)?;
                        state.policies().record_site_blocked_request(owner_host);
                    } else {
                        if site_active {
                            let strip_cookies = match site_rule.cookie_policy {
                                super::site_protections::CookiePolicy::AllowAll => false,
                                super::site_protections::CookiePolicy::BlockAll => true,
                                super::site_protections::CookiePolicy::BlockThirdParty => {
                                    matches!((&target, &owner), (Some(t), Some(o)) if super::site_protections::is_third_party(t, o))
                                }
                            };
                            if strip_cookies {
                                if let Ok(headers) = request.Headers() {
                                    crate::error_log::ignored(headers.RemoveHeader(w!("Cookie")));
                                }
                            }
                        }
                        if let Ok(settings) = state.policies().gpc_settings().lock() {
                            if let (Some(target), Some(owner)) = (&target, &owner) {
                                if settings.applies_to(target) && settings.applies_to(owner) {
                                    request.Headers()?.SetHeader(w!("Sec-GPC"), w!("1"))?;
                                }
                            }
                        }
                    }
                    Ok(())
                }))),
                &mut token,
            )?;
            Ok(())
        })();
        if let Err(error) = result {
            crate::error_log::warn(&format!(
                "Could not install WebView request filtering: {error}"
            ));
            crate::error_log::ignored(crate::security::emit_shell(
                &error_app,
                "browser-error",
                "Network request filtering could not be installed for a page",
            ));
        }
    })
    .map_err(|error| error.to_string())
}

fn canonical_request_url(raw: &str) -> Option<String> {
    let mut url = url::Url::parse(raw).ok()?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn canonical_parsed_url(parsed: Option<&url::Url>) -> Option<String> {
    let mut url = parsed?.clone();
    url.set_fragment(None);
    Some(url.to_string())
}
