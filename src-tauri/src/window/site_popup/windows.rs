use crate::isolate::MainThread as _;
use crate::isolate::PlatformAccess as _;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};
use tauri::{AppHandle, LogicalSize, Url, Webview};
use tauri_runtime::webview::{NewWindowFeatures, NewWindowOpener};
use webview2_com::{
    CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*, NewWindowRequestedEventHandler,
    WindowCloseRequestedEventHandler,
};
use windows_core::{Interface, BOOL, PWSTR};

struct Request {
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}
impl Drop for Request {
    fn drop(&mut self) {
        crate::error_log::ignored(unsafe { self.deferral.Complete() });
    }
}

// WebView2 objects stay on their UI thread. Only the lookup key crosses the event loop.
thread_local! {
    static OPEN: RefCell<HashMap<u64, Box<dyn FnOnce()>>> = RefCell::default();
    static ATTACH: RefCell<HashMap<u64, Request>> = RefCell::default();
}
static NEXT: AtomicU64 = AtomicU64::new(1);

fn attach(id: u64, request: Request, window: tauri::WebviewWindow) {
    ATTACH.with_borrow_mut(|pending| pending.insert(id, request));
    let host = window.clone();
    if let Err(error) = window.with_webview_isolated(move |platform| {
        let request = ATTACH
            .with_borrow_mut(|pending| pending.remove(&id))
            .expect("pending popup");
        let result = unsafe {
            (|| -> windows_core::Result<()> {
                let target = platform.controller().CoreWebView2()?;
                if host.label().starts_with("site-popup-") {
                    let close = host.clone();
                    target.add_WindowCloseRequested(
                        &WindowCloseRequestedEventHandler::create(crate::isolate::com::event(
                            Box::new(move |_, _| {
                                crate::error_log::ignored(close.destroy());
                                Ok(())
                            }),
                        )),
                        &mut 0,
                    )?;
                }
                request.args.SetNewWindow(&target)
            })()
        };
        if let Err(error) = result {
            crate::error_log::warn(&format!("Could not attach WebView2 popup: {error}"));
            crate::error_log::ignored(host.destroy());
        }
    }) {
        ATTACH.with_borrow_mut(|pending| pending.remove(&id));
        crate::error_log::warn(&format!("Could not access popup WebView2: {error}"));
        crate::error_log::ignored(window.destroy());
    }
}

unsafe fn handle(
    app: &AppHandle,
    tab: &str,
    token: &str,
    opener: NewWindowOpener,
    args: ICoreWebView2NewWindowRequestedEventArgs,
) -> windows_core::Result<()> {
    args.SetHandled(true)?;
    let mut raw = PWSTR::null();
    args.Uri(&mut raw)?;
    let uri = CoTaskMemPWSTR::from(raw).to_string();
    let Ok(url) = Url::parse(if uri.is_empty() { "about:blank" } else { &uri }) else {
        return Ok(());
    };

    let mut gesture = BOOL::default();
    args.IsUserInitiated(&mut gesture)?;
    // As in Chrome, pages of extensions are not held back by the pop-up blocker: an extension's
    // welcome or options page may open a tab without a click.
    let mut source = PWSTR::null();
    opener.webview.Source(&mut source)?;
    let from_extension = Url::parse(&CoTaskMemPWSTR::from(source).to_string())
        .is_ok_and(|opener| crate::extensions::pages::is_extension_page(&opener));
    let geometry = args.WindowFeatures()?;
    let (mut sized, mut positioned) = (BOOL::default(), BOOL::default());
    geometry.HasSize(&mut sized)?;
    geometry.HasPosition(&mut positioned)?;
    let size = if sized.as_bool() {
        let (mut width, mut height) = (0, 0);
        geometry.Width(&mut width)?;
        geometry.Height(&mut height)?;
        Some(LogicalSize::new(width as f64, height as f64))
    } else {
        None
    };
    let mut name = PWSTR::null();
    args.cast::<ICoreWebView2NewWindowRequestedEventArgs2>()?
        .Name(&mut name)?;
    let name = CoTaskMemPWSTR::from(name).to_string();
    let link = size.is_none()
        && !positioned.as_bool()
        && (name.is_empty() || name.eq_ignore_ascii_case("_blank"));
    let features = NewWindowFeatures::new(size, None, opener);
    let request = Request {
        deferral: args.GetDeferral()?,
        args,
    };
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (owner, tab, token) = (app.clone(), tab.to_owned(), token.to_owned());
    let open = move || {
        if let Some(window) = super::open(
            &owner,
            &tab,
            &token,
            url,
            features,
            gesture.as_bool() || from_extension,
            link,
        ) {
            attach(id, request, window);
        }
    };
    OPEN.with_borrow_mut(|pending| pending.insert(id, Box::new(open)));
    // Creating a controller inside NewWindowRequested would re-enter WebView2.
    let dispatch = app.clone();
    tauri::async_runtime::spawn(async move {
        crate::error_log::ignored(dispatch.run_on_main_thread_isolated(move || {
            let open = OPEN.with_borrow_mut(|pending| pending.remove(&id));
            if let Some(open) = open {
                open();
            }
        }));
    });
    Ok(())
}

pub(in crate::window) fn install(
    app: &AppHandle,
    view: &Webview,
    tab: &str,
    token: &str,
) -> Result<(), String> {
    let (app, tab, token) = (app.clone(), tab.to_owned(), token.to_owned());
    view.with_webview_isolated(move |platform| unsafe {
        let result = platform.controller().CoreWebView2().and_then(|core| {
            let environment = platform.environment();
            core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(crate::isolate::com::event(Box::new(
                    move |source, args| {
                        if let (Some(webview), Some(args)) = (source, args) {
                            let opener = NewWindowOpener {
                                webview,
                                environment: environment.clone(),
                            };
                            if let Err(error) = handle(&app, &tab, &token, opener, args) {
                                crate::error_log::warn(&format!(
                                    "WebView2 popup request failed: {error}"
                                ));
                            }
                        }
                        Ok(())
                    },
                ))),
                &mut 0,
            )
        });
        if let Err(error) = result {
            crate::error_log::warn(&format!(
                "Could not install WebView2 popup handler: {error}"
            ));
        }
    })
    .map_err(|e| e.to_string())
}
