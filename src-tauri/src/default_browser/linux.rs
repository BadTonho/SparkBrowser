//! Linux default-browser detection and configuration via `xdg-settings` / `xdg-mime`.
//!
//! When installed via `.deb` or `.rpm`, Spark's system `.desktop` file is used directly.
//! When running as an AppImage or portable binary without an installed `.desktop` file,
//! a user-scoped desktop entry is written to `~/.local/share/applications/org.spark.browser.desktop`.

use super::{DefaultBrowserState, DefaultBrowserStatus};
use crate::error_log::{self, Level};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USER_DESKTOP_ID: &str = "org.spark.browser.desktop";
const KNOWN_DESKTOP_IDS: &[&str] = &["Spark.desktop", "spark.desktop", USER_DESKTOP_ID];

pub fn status() -> DefaultBrowserStatus {
    let state = query_default_desktop()
        .map(|desktop| {
            if is_spark_desktop(&desktop) {
                DefaultBrowserState::Default
            } else {
                DefaultBrowserState::NotDefault
            }
        })
        .unwrap_or(DefaultBrowserState::Unknown);

    DefaultBrowserStatus {
        state,
        supported: true,
        can_set_directly: true,
        platform: "linux",
    }
}

pub fn request_default() -> Result<DefaultBrowserStatus, String> {
    let desktop_id = ensure_desktop_entry()?;
    let set_via_settings =
        run_command_status("xdg-settings", &["set", "default-web-browser", &desktop_id]);
    let set_via_mime = run_command_status(
        "xdg-mime",
        &[
            "default",
            &desktop_id,
            "x-scheme-handler/http",
            "x-scheme-handler/https",
        ],
    );

    if !set_via_settings && !set_via_mime {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not set Spark as the default browser on Linux",
            &format!("Both xdg-settings and xdg-mime failed for desktop entry {desktop_id}"),
        );
        return Err("default_browser.set_failed".into());
    }

    Ok(status())
}

fn is_spark_desktop(desktop_id: &str) -> bool {
    let trimmed = desktop_id.trim();
    KNOWN_DESKTOP_IDS
        .iter()
        .any(|known| trimmed.eq_ignore_ascii_case(known))
}

fn query_default_desktop() -> Option<String> {
    if let Some(value) = run_command_stdout("xdg-settings", &["get", "default-web-browser"]) {
        if !value.is_empty() {
            return Some(value);
        }
    }
    run_command_stdout("xdg-mime", &["query", "default", "x-scheme-handler/https"])
        .filter(|value| !value.is_empty())
}

fn run_command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Some(text)
}

fn run_command_status(program: &str, args: &[&str]) -> bool {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) => status.success(),
        Err(error) => {
            error_log::report(
                Level::Warning,
                "default-browser",
                &format!("Failed to invoke {program}"),
                &error.to_string(),
            );
            false
        }
    }
}

fn ensure_desktop_entry() -> Result<String, String> {
    if let Some(existing) = find_installed_desktop_id() {
        return Ok(existing);
    }
    let Some(user_apps_dir) = user_applications_dir() else {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not locate the user applications directory on Linux",
            "dirs::data_local_dir returned None",
        );
        return Err("default_browser.register_failed".into());
    };
    let binary = resolve_launch_binary().map_err(|details| {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not locate the Spark binary for Linux desktop registration",
            &details,
        );
        "default_browser.register_failed".to_string()
    })?;
    std::fs::create_dir_all(&user_apps_dir).map_err(|error| {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not create the user applications directory on Linux",
            &error.to_string(),
        );
        "default_browser.register_failed".to_string()
    })?;
    let entry_path = user_apps_dir.join(USER_DESKTOP_ID);
    let content = render_desktop_entry(&binary);
    std::fs::write(&entry_path, content).map_err(|error| {
        error_log::report(
            Level::Error,
            "default-browser",
            "Could not write the Spark desktop entry on Linux",
            &format!("{}: {error}", entry_path.display()),
        );
        "default_browser.register_failed".to_string()
    })?;
    Ok(USER_DESKTOP_ID.to_string())
}

fn user_applications_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("applications"))
}

fn find_installed_desktop_id() -> Option<String> {
    let mut dirs_to_check = Vec::new();
    if let Some(user_dir) = user_applications_dir() {
        dirs_to_check.push(user_dir);
    }
    dirs_to_check.push(PathBuf::from("/usr/local/share/applications"));
    dirs_to_check.push(PathBuf::from("/usr/share/applications"));

    for dir in dirs_to_check {
        for candidate in KNOWN_DESKTOP_IDS {
            if dir.join(candidate).is_file() {
                return Some((*candidate).to_string());
            }
        }
    }
    None
}

fn resolve_launch_binary() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(appimage));
    }
    std::env::current_exe().map_err(|error| error.to_string())
}

fn render_desktop_entry(binary: &Path) -> String {
    let escaped = escape_desktop_exec_arg(&binary.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Name=Spark\n\
         Comment=Spark Web Browser\n\
         Exec={escaped} %u\n\
         Terminal=false\n\
         Type=Application\n\
         Categories=Network;WebBrowser;\n\
         MimeType=x-scheme-handler/http;x-scheme-handler/https;\n\
         StartupWMClass=spark\n"
    )
}

fn escape_desktop_exec_arg(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_all_spark_desktop_ids() {
        assert!(is_spark_desktop("Spark.desktop"));
        assert!(is_spark_desktop("spark.desktop\n"));
        assert!(is_spark_desktop("org.spark.browser.desktop"));
        assert!(!is_spark_desktop("firefox.desktop"));
        assert!(!is_spark_desktop(""));
    }

    #[test]
    fn rendered_desktop_entry_includes_url_placeholder_and_http_handlers() {
        let content = render_desktop_entry(Path::new("/opt/Spark/Spark.AppImage"));
        assert!(content.contains("Exec=\"/opt/Spark/Spark.AppImage\" %u"));
        assert!(content.contains("Categories=Network;WebBrowser;"));
        assert!(content.contains("MimeType=x-scheme-handler/http;x-scheme-handler/https;"));
        assert!(!content.contains("text/html"));
    }
}
