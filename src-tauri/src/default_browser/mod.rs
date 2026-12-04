//! Default web browser registration and status detection for Windows and Linux.
//!
//! Spark intentionally restricts external launches to `http://` and `https://` URLs (never
//! `file://`), so registration only declares HTTP/HTTPS URL associations.
//!
//! Automated tests (`cfg!(test)` or `org.spark.browser.native-tests`) never touch the host
//! operating system's registry or `xdg-settings`.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
pub(crate) mod windows;

use serde::Serialize;
use tauri::AppHandle;

const NATIVE_TESTS_IDENTIFIER: &str = "org.spark.browser.native-tests";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultBrowserState {
    Default,
    NotDefault,
    Unknown,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DefaultBrowserStatus {
    pub state: DefaultBrowserState,
    pub supported: bool,
    /// `true` on Linux (Spark can set itself via `xdg-settings`), `false` on Windows
    /// (Windows 10/11 require confirmation in the OS Default Apps settings screen).
    pub can_set_directly: bool,
    pub platform: &'static str,
}

impl DefaultBrowserStatus {
    pub fn unsupported() -> Self {
        Self {
            state: DefaultBrowserState::Unsupported,
            supported: false,
            can_set_directly: false,
            platform: platform_name(),
        }
    }
}

pub fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// Whether this process is allowed to query and register default-browser integration on the host.
pub fn supported(app: &AppHandle) -> bool {
    supported_for_identifier(&app.config().identifier)
}

fn supported_for_identifier(identifier: &str) -> bool {
    cfg!(any(windows, target_os = "linux")) && !cfg!(test) && identifier != NATIVE_TESTS_IDENTIFIER
}

pub fn status(app: &AppHandle) -> DefaultBrowserStatus {
    if !supported(app) {
        return DefaultBrowserStatus::unsupported();
    }
    #[cfg(windows)]
    {
        windows::status()
    }
    #[cfg(target_os = "linux")]
    {
        linux::status()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        DefaultBrowserStatus::unsupported()
    }
}

pub fn request_default(app: &AppHandle) -> Result<DefaultBrowserStatus, String> {
    if !supported(app) {
        return Err("default_browser.unsupported".into());
    }
    #[cfg(windows)]
    {
        windows::request_default()
    }
    #[cfg(target_os = "linux")]
    {
        linux::request_default()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("default_browser.unsupported".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_test_identifier_is_never_supported() {
        assert!(!supported_for_identifier(NATIVE_TESTS_IDENTIFIER));
        // Inside unit tests `cfg!(test)` is also true, preventing host OS writes.
        assert!(!supported_for_identifier("org.spark.browser"));
    }

    #[test]
    fn unsupported_status_reports_expected_fields() {
        let status = DefaultBrowserStatus::unsupported();
        assert_eq!(status.state, DefaultBrowserState::Unsupported);
        assert!(!status.supported);
        assert!(!status.can_set_directly);
    }
}
