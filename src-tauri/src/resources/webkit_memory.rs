//! Linux WebKit2GTK memory pressure and cache model tuning.
//!
//! Configures WebKitGTK's `WebKitMemoryPressureSettings` (resolved dynamically via `dlsym` so
//! Spark still builds and runs cleanly against WebKitGTK 2.24+) and switches `CacheModel` between
//! `WebBrowser` (normal) and `DocumentViewer` (Ultra Performance) to reclaim caches earlier.
use tauri::AppHandle;
#[cfg(target_os = "linux")]
use tauri::{Manager, Webview};

/// Memory pressure parameters applied to WebKitGTK's `WebKitWebsiteDataManager`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemoryPolicy {
    pub memory_limit_mib: u32,
    pub conservative_threshold: f64,
    pub strict_threshold: f64,
    pub poll_interval_seconds: f64,
    pub document_viewer_cache: bool,
}

/// Returns the WebKitGTK memory policy for normal vs Ultra Performance mode.
pub const fn policy_for(ultra: bool) -> MemoryPolicy {
    if ultra {
        MemoryPolicy {
            memory_limit_mib: 512,
            conservative_threshold: 0.25,
            strict_threshold: 0.40,
            poll_interval_seconds: 15.0,
            document_viewer_cache: true,
        }
    } else {
        MemoryPolicy {
            memory_limit_mib: 1024,
            conservative_threshold: 0.33,
            strict_threshold: 0.50,
            poll_interval_seconds: 30.0,
            document_viewer_cache: false,
        }
    }
}

/// Applies the current memory policy to every open WebView's WebKitGTK context on Linux.
pub fn apply_to_app(app: &AppHandle, ultra: bool) {
    #[cfg(target_os = "linux")]
    {
        for view in app.webviews().into_values() {
            apply_to_webview(&view, ultra);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (app, ultra);
}

/// Applies the WebKitGTK memory pressure settings and cache model to a single WebView's context.
#[cfg(target_os = "linux")]
pub fn apply_to_webview(view: &Webview, ultra: bool) {
    use crate::isolate::PlatformAccess as _;
    let policy = policy_for(ultra);
    crate::error_log::ignored(view.with_webview_isolated(move |platform| {
        use gtk::glib::translate::ToGlibPtr;
        use webkit2gtk::{CacheModel, WebContextExt, WebViewExt};
        let Some(context) = platform.inner().context() else {
            return;
        };
        context.set_cache_model(if policy.document_viewer_cache {
            CacheModel::DocumentViewer
        } else {
            CacheModel::WebBrowser
        });
        if let Some(manager) = context.website_data_manager() {
            apply_pressure_settings(manager.to_glib_none().0, policy);
        }
    }));
}

#[cfg(target_os = "linux")]
fn apply_pressure_settings(
    manager: *mut webkit2gtk_sys::WebKitWebsiteDataManager,
    policy: MemoryPolicy,
) {
    use std::ffi::{c_char, c_void};

    unsafe fn sym(name: &[u8]) -> Option<*mut c_void> {
        let ptr = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr().cast::<c_char>());
        if ptr.is_null() {
            None
        } else {
            Some(ptr)
        }
    }

    // SAFETY: Each symbol signature matches WebKitGTK 2.34+ (`webkit2gtk-4.1`). If any symbol is
    // absent on an older WebKitGTK build, we bail out cleanly without calling it.
    unsafe {
        let (
            Some(new_fn),
            Some(set_limit_fn),
            Some(set_conservative_fn),
            Some(set_strict_fn),
            Some(set_poll_fn),
            Some(free_fn),
            Some(apply_fn),
        ) = (
            sym(b"webkit_memory_pressure_settings_new\0"),
            sym(b"webkit_memory_pressure_settings_set_memory_limit\0"),
            sym(b"webkit_memory_pressure_settings_set_conservative_threshold\0"),
            sym(b"webkit_memory_pressure_settings_set_strict_threshold\0"),
            sym(b"webkit_memory_pressure_settings_set_poll_interval\0"),
            sym(b"webkit_memory_pressure_settings_free\0"),
            sym(b"webkit_website_data_manager_set_memory_pressure_settings\0"),
        )
        else {
            return;
        };

        let new: unsafe extern "C" fn() -> *mut c_void = std::mem::transmute(new_fn);
        let set_limit: unsafe extern "C" fn(*mut c_void, u32) = std::mem::transmute(set_limit_fn);
        let set_conservative: unsafe extern "C" fn(*mut c_void, f64) =
            std::mem::transmute(set_conservative_fn);
        let set_strict: unsafe extern "C" fn(*mut c_void, f64) = std::mem::transmute(set_strict_fn);
        let set_poll: unsafe extern "C" fn(*mut c_void, f64) = std::mem::transmute(set_poll_fn);
        let free: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(free_fn);
        let apply: unsafe extern "C" fn(
            *mut webkit2gtk_sys::WebKitWebsiteDataManager,
            *mut c_void,
        ) = std::mem::transmute(apply_fn);

        let settings = new();
        if settings.is_null() {
            return;
        }
        set_limit(settings, policy.memory_limit_mib);
        set_conservative(settings, policy.conservative_threshold);
        set_strict(settings, policy.strict_threshold);
        set_poll(settings, policy.poll_interval_seconds);
        apply(manager, settings);
        free(settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ultra_policy_is_stricter_than_normal_policy() {
        let normal = policy_for(false);
        let ultra = policy_for(true);
        assert!(ultra.memory_limit_mib < normal.memory_limit_mib);
        assert!(ultra.conservative_threshold < normal.conservative_threshold);
        assert!(ultra.strict_threshold < normal.strict_threshold);
        assert!(ultra.poll_interval_seconds < normal.poll_interval_seconds);
        assert!(!normal.document_viewer_cache);
        assert!(ultra.document_viewer_cache);
    }
}
