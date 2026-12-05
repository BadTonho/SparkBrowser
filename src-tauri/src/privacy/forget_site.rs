//! Clears cookies and site storage for a specific host when its last tab closes ("Forget me on close").
#[cfg(windows)]
use crate::isolate::PlatformAccess as _;
use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

/// Clears cookies for `host` on Windows using WebView2's `ICoreWebView2CookieManager`.
/// On other platforms, logs an informational note and returns cleanly.
#[cfg(windows)]
pub fn clear_site_data(app: &AppHandle, host: &str) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
    use windows_core::{Interface, HSTRING};

    let Some(canonical) = super::site_protections::normalize_site_host(host) else {
        return;
    };
    let domain = format!(".{canonical}");
    let exact = canonical.clone();
    // Pick any live content WebView (or the main shell) sharing the profile to reach CookieManager.
    let target_view = app
        .webviews()
        .into_values()
        .find(|view| view.label().starts_with("tab-"))
        .or_else(|| app.get_webview("main"));
    let Some(view) = target_view else {
        return;
    };
    let log_host = canonical.clone();
    let result = view.with_webview_isolated(move |platform| unsafe {
        let op = (|| -> windows_core::Result<()> {
            let core = platform.controller().CoreWebView2()?;
            let core2: ICoreWebView2_2 = core.cast()?;
            let manager = core2.CookieManager()?;
            let empty = HSTRING::from("");
            let path = HSTRING::from("/");
            let domain_h = HSTRING::from(domain.as_str());
            let exact_h = HSTRING::from(exact.as_str());
            manager.DeleteCookiesWithDomainAndPath(&empty, &domain_h, &path)?;
            manager.DeleteCookiesWithDomainAndPath(&empty, &exact_h, &path)?;
            Ok(())
        })();
        if let Err(error) = op {
            crate::error_log::warn(&format!(
                "Could not clear cookies on close for {log_host}: {error}"
            ));
        }
    });
    if let Err(error) = result {
        crate::error_log::warn(&format!(
            "Could not schedule cookie cleanup for {canonical}: {error}"
        ));
    }
}

#[cfg(not(windows))]
pub fn clear_site_data(_app: &AppHandle, host: &str) {
    crate::error_log::report(
        crate::error_log::Level::Info,
        "native",
        &format!("Per-site cookie cleanup on close is not available on this platform for {host}"),
        "",
    );
}
