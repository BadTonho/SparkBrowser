//! Windows default-browser registration (`HKCU`) and status detection.
//!
//! Registers Spark under `HKCU\Software\Classes\SparkURL`,
//! `HKCU\Software\Clients\StartMenuInternet\Spark`, and `HKCU\Software\RegisteredApplications`
//! for `http` and `https` URLs, then opens Windows Default Apps settings so the user can confirm.

use super::{DefaultBrowserState, DefaultBrowserStatus};
use crate::error_log::{self, Level};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Shell::{SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const PROG_ID: &str = "SparkURL";
pub const APP_NAME: &str = "Spark";
const APP_DESCRIPTION: &str = "Spark Web Browser";
const PROG_ID_KEY: &str = r"Software\Classes\SparkURL";
const PROG_ID_ICON_KEY: &str = r"Software\Classes\SparkURL\DefaultIcon";
const PROG_ID_COMMAND_KEY: &str = r"Software\Classes\SparkURL\shell\open\command";
const START_MENU_KEY: &str = r"Software\Clients\StartMenuInternet\Spark";
const START_MENU_ICON_KEY: &str = r"Software\Clients\StartMenuInternet\Spark\DefaultIcon";
const START_MENU_COMMAND_KEY: &str = r"Software\Clients\StartMenuInternet\Spark\shell\open\command";
const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\Spark\Capabilities";
const URL_ASSOCIATIONS_KEY: &str =
    r"Software\Clients\StartMenuInternet\Spark\Capabilities\URLAssociations";
const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
const HTTP_USER_CHOICE_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice";
const HTTPS_USER_CHOICE_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";

pub fn status() -> DefaultBrowserStatus {
    let https = read_hkcu_string(HTTPS_USER_CHOICE_KEY, "ProgId");
    let http = read_hkcu_string(HTTP_USER_CHOICE_KEY, "ProgId");
    let state = evaluate_prog_ids(http.as_deref(), https.as_deref());
    DefaultBrowserStatus {
        state,
        supported: true,
        can_set_directly: false,
        platform: "windows",
    }
}

pub fn request_default() -> Result<DefaultBrowserStatus, String> {
    let exe = std::env::current_exe().map_err(|error| {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not locate the Spark executable for Windows registration",
            &error.to_string(),
        );
        "default_browser.register_failed".to_string()
    })?;
    register_for_current_user(&exe)?;
    open_default_apps_settings()?;
    Ok(status())
}

fn evaluate_prog_ids(http: Option<&str>, https: Option<&str>) -> DefaultBrowserState {
    match (http, https) {
        (Some(http_id), Some(https_id)) => {
            if is_spark_prog_id(http_id) && is_spark_prog_id(https_id) {
                DefaultBrowserState::Default
            } else {
                DefaultBrowserState::NotDefault
            }
        }
        (Some(_), None) | (None, Some(_)) => DefaultBrowserState::NotDefault,
        (None, None) => DefaultBrowserState::Unknown,
    }
}

fn is_spark_prog_id(prog_id: &str) -> bool {
    prog_id.trim().eq_ignore_ascii_case(PROG_ID)
}

fn format_open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

fn format_launch_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn format_default_icon(exe: &Path) -> String {
    format!("{},0", exe.display())
}

fn to_wide_null(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn write_hkcu_string(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    let wide_subkey = to_wide_null(subkey);
    let mut handle = HKEY::default();
    let create_err = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut handle,
            None,
        )
    };
    if create_err.is_err() {
        return Err(format!(
            "RegCreateKeyExW({subkey}) failed with code {}",
            create_err.0
        ));
    }

    let wide_name = name.map(to_wide_null);
    let name_ptr = wide_name
        .as_ref()
        .map_or(PCWSTR::null(), |buf| PCWSTR(buf.as_ptr()));
    let wide_value = to_wide_null(value);
    let bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(wide_value.as_ptr().cast::<u8>(), wide_value.len() * 2)
    };
    let set_err = unsafe { RegSetValueExW(handle, name_ptr, Some(0), REG_SZ, Some(bytes)) };
    let close_err = unsafe { RegCloseKey(handle) };
    if close_err.is_err() {
        error_log::report(
            Level::Warning,
            "default-browser",
            "Could not close Windows registry key handle",
            &format!("{subkey}: code {}", close_err.0),
        );
    }
    if set_err.is_err() {
        return Err(format!(
            "RegSetValueExW({subkey}, {:?}) failed with code {}",
            name, set_err.0
        ));
    }
    Ok(())
}

pub(crate) fn read_hkcu_string(subkey: &str, value_name: &str) -> Option<String> {
    let wide_subkey = to_wide_null(subkey);
    let wide_name = to_wide_null(value_name);
    let mut size: u32 = 0;
    let query_size = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            PCWSTR(wide_name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if query_size.is_err() || size < 2 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut read_size = (buffer.len() * 2) as u32;
    let query_data = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            PCWSTR(wide_name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut read_size),
        )
    };
    if query_data.is_err() {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}

fn register_for_current_user(exe: &Path) -> Result<(), String> {
    let open_command = format_open_command(exe);
    let launch_command = format_launch_command(exe);
    let default_icon = format_default_icon(exe);

    let entries: &[(&str, Option<&str>, &str)] = &[
        (PROG_ID_KEY, None, "Spark URL"),
        (PROG_ID_KEY, Some("URL Protocol"), ""),
        (PROG_ID_ICON_KEY, None, &default_icon),
        (PROG_ID_COMMAND_KEY, None, &open_command),
        (START_MENU_KEY, None, APP_NAME),
        (START_MENU_ICON_KEY, None, &default_icon),
        (START_MENU_COMMAND_KEY, None, &launch_command),
        (CAPABILITIES_KEY, Some("ApplicationName"), APP_NAME),
        (
            CAPABILITIES_KEY,
            Some("ApplicationDescription"),
            APP_DESCRIPTION,
        ),
        (URL_ASSOCIATIONS_KEY, Some("http"), PROG_ID),
        (URL_ASSOCIATIONS_KEY, Some("https"), PROG_ID),
        (REGISTERED_APPS_KEY, Some(APP_NAME), CAPABILITIES_KEY),
    ];

    for (subkey, name, value) in entries {
        if let Err(details) = write_hkcu_string(subkey, *name, value) {
            error_log::report(
                Level::Error,
                "default-browser",
                "Could not register Spark as a Windows browser",
                &details,
            );
            return Err("default_browser.register_failed".into());
        }
    }

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

fn open_default_apps_settings() -> Result<(), String> {
    let deep_link = to_wide_null("ms-settings:defaultapps?registeredAppUser=Spark");
    let first = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(deep_link.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (first.0 as isize) > 32 {
        return Ok(());
    }

    let fallback = to_wide_null("ms-settings:defaultapps");
    let second = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(fallback.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (second.0 as isize) > 32 {
        return Ok(());
    }

    error_log::report(
        Level::Error,
        "default-browser",
        "Could not open Windows Default Apps settings",
        &format!(
            "ShellExecuteW returned {} for deep link and {} for fallback",
            first.0 as isize, second.0 as isize
        ),
    );
    Err("default_browser.open_settings_failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prog_id_evaluation_requires_both_http_and_https() {
        assert_eq!(
            evaluate_prog_ids(Some("SparkURL"), Some("SparkURL")),
            DefaultBrowserState::Default
        );
        assert_eq!(
            evaluate_prog_ids(Some("sparkurl"), Some("SPARKURL")),
            DefaultBrowserState::Default
        );
        assert_eq!(
            evaluate_prog_ids(Some("SparkURL"), Some("ChromeHTML")),
            DefaultBrowserState::NotDefault
        );
        assert_eq!(
            evaluate_prog_ids(Some("MSEdgeHTM"), Some("MSEdgeHTM")),
            DefaultBrowserState::NotDefault
        );
        assert_eq!(
            evaluate_prog_ids(Some("SparkURL"), None),
            DefaultBrowserState::NotDefault
        );
        assert_eq!(evaluate_prog_ids(None, None), DefaultBrowserState::Unknown);
    }

    #[test]
    fn windows_command_formatting_quotes_paths() {
        let exe = Path::new(r"C:\Users\Alex\AppData\Local\Spark\Spark.exe");
        assert_eq!(
            format_open_command(exe),
            r#""C:\Users\Alex\AppData\Local\Spark\Spark.exe" "%1""#
        );
        assert_eq!(
            format_launch_command(exe),
            r#""C:\Users\Alex\AppData\Local\Spark\Spark.exe""#
        );
        assert_eq!(
            format_default_icon(exe),
            r"C:\Users\Alex\AppData\Local\Spark\Spark.exe,0"
        );
    }
}
