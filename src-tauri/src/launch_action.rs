//! What a launch asks Spark to do, as the taskbar icon menu (and the Linux desktop actions) ask it:
//! a new window, a new private window or a page. A running Spark receives it through
//! `instance_link`; a starting one runs it once its pages are on screen (after the app lock opens).
use crate::error_log::{self, Level};
use crate::private_session::{self, PrivateRole};
use crate::state::{browser_state::BrowserState, tab_model::MAIN_WINDOW_ID};
use crate::sync::Mutex;
use std::path::Path;
use tauri::{AppHandle, Manager};

pub const NEW_WINDOW_FLAG: &str = "--new-window";
pub const NEW_PRIVATE_WINDOW_FLAG: &str = "--new-private-window";
pub const OPEN_URL_FLAG: &str = "--open-url";
const NEW_WINDOW: &str = "new-window";
const NEW_PRIVATE_WINDOW: &str = "new-private-window";
const OPEN_URL_PREFIX: &str = "open-url ";
const MAX_URL: usize = 2048;
/// Requests kept while the profile is locked; more than this is not somebody clicking a menu.
const MAX_PENDING: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub enum LaunchAction {
    NewWindow,
    NewPrivateWindow,
    OpenUrl(String),
}

/// The address in its normalized form, only for web pages without credentials in them.
pub fn web_url(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    let web = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none();
    (web && url.as_str().len() <= MAX_URL).then(|| url.to_string())
}

/// The action named by the command line. `Ok(None)` for an ordinary launch.
pub fn parse(args: &[String]) -> Result<Option<LaunchAction>, String> {
    if let Some(position) = args.iter().position(|arg| arg == OPEN_URL_FLAG) {
        return args
            .get(position + 1)
            .and_then(|raw| web_url(raw))
            .map(|url| Some(LaunchAction::OpenUrl(url)))
            .ok_or_else(|| "launch.invalid_url".into());
    }
    Ok(if args.iter().any(|arg| arg == NEW_PRIVATE_WINDOW_FLAG) {
        Some(LaunchAction::NewPrivateWindow)
    } else if args.iter().any(|arg| arg == NEW_WINDOW_FLAG) {
        Some(LaunchAction::NewWindow)
    } else {
        None
    })
}

impl LaunchAction {
    /// The line sent to a running Spark.
    pub fn to_wire(&self) -> String {
        match self {
            Self::NewWindow => NEW_WINDOW.into(),
            Self::NewPrivateWindow => NEW_PRIVATE_WINDOW.into(),
            Self::OpenUrl(url) => format!("{OPEN_URL_PREFIX}{url}"),
        }
    }

    pub fn from_wire(line: &str) -> Option<Self> {
        match line {
            NEW_WINDOW => Some(Self::NewWindow),
            NEW_PRIVATE_WINDOW => Some(Self::NewPrivateWindow),
            _ => line
                .strip_prefix(OPEN_URL_PREFIX)
                .and_then(web_url)
                .map(Self::OpenUrl),
        }
    }
}

/// Managed state: requests waiting for the pages to be on screen.
#[derive(Default)]
pub struct PendingLaunches(Mutex<Vec<LaunchAction>>);

pub fn keep_for_later(app: &AppHandle, action: LaunchAction) {
    let Some(pending) = app.try_state::<PendingLaunches>() else {
        error_log::warn("A launch request was dropped: there is nowhere to keep it");
        return;
    };
    match pending.0.lock() {
        Ok(mut actions) if actions.len() < MAX_PENDING => actions.push(action),
        Ok(_) => error_log::warn("A launch request was dropped: too many are waiting"),
        Err(error) => error_log::report(
            Level::Error,
            "launch",
            "A launch request could not be kept for later",
            &error.to_string(),
        ),
    };
}

/// Runs what was waiting. Called once the pages are on screen.
pub fn run_pending(app: &AppHandle) {
    let Some(pending) = app.try_state::<PendingLaunches>() else {
        return;
    };
    let actions = pending
        .0
        .lock()
        .map(|mut actions| std::mem::take(&mut *actions));
    let actions = match actions {
        Ok(actions) => actions,
        Err(error) => {
            error_log::report(
                Level::Error,
                "launch",
                "The waiting launch requests could not be read",
                &error.to_string(),
            );
            return;
        }
    };
    for action in actions {
        spawn(app, action);
    }
}

pub fn spawn(app: &AppHandle, action: LaunchAction) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run(&app, &action).await {
            // The address is left out of the log.
            let what = match action {
                LaunchAction::NewWindow => "a new window",
                LaunchAction::NewPrivateWindow => "a new private window",
                LaunchAction::OpenUrl(_) => "a page in a new tab",
            };
            error_log::report(
                Level::Error,
                "launch",
                &format!("Spark could not open {what} asked for by a launch"),
                &error,
            );
        }
    });
}

async fn run(app: &AppHandle, action: &LaunchAction) -> Result<(), String> {
    match action {
        LaunchAction::NewWindow => {
            let id = crate::window::browser_windows::open(app, MAIN_WINDOW_ID).await?;
            bring_forward(app, &id);
        }
        LaunchAction::NewPrivateWindow => {
            private_session::open_window(app, &app.state::<PrivateRole>())?;
        }
        LaunchAction::OpenUrl(url) => {
            let state = app.state::<BrowserState>();
            let _operation = state.session().operation().await;
            crate::state::session_ops::tabs::open_url_in_window(app, &state, url, MAIN_WINDOW_ID)?;
            bring_forward(app, MAIN_WINDOW_ID);
        }
    }
    Ok(())
}

/// A window that already hosts its tab is only found as a `Window`.
pub fn bring_forward(app: &AppHandle, window_id: &str) {
    if let Some(window) = app.get_window(window_id) {
        crate::error_log::ignored(window.unminimize());
        crate::error_log::ignored(window.set_focus());
    }
}

/// A private window asked for while Spark is closed opens alone. `Ok(false)` when the profile has an
/// app lock: Spark then starts normally, so the lock is answered before anything of the profile is
/// copied.
pub fn open_private_alone(data: &Path, local: &Path) -> Result<bool, String> {
    let database = crate::database::connection::database_path(data);
    if database.is_file() {
        let conn = rusqlite::Connection::open_with_flags(
            &database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| e.to_string())?;
        if crate::app_lock::ops::is_enabled(&conn)? {
            return Ok(false);
        }
    }
    private_session::spawn_window(local, data)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn the_command_line_names_at_most_one_action() {
        assert_eq!(parse(&args(&["spark"])), Ok(None));
        assert_eq!(
            parse(&args(&["spark", "--profile", "default", "--new-window"])),
            Ok(Some(LaunchAction::NewWindow))
        );
        assert_eq!(
            parse(&args(&["spark", "--new-private-window"])),
            Ok(Some(LaunchAction::NewPrivateWindow))
        );
        assert_eq!(
            parse(&args(&["spark", "--open-url", "https://example.com"])),
            Ok(Some(LaunchAction::OpenUrl("https://example.com/".into())))
        );
    }

    #[test]
    fn only_web_addresses_without_credentials_are_opened() {
        for bad in [
            "file:///c:/secret",
            "javascript:alert(1)",
            "spark://settings",
            "https://user:pass@example.com/",
            "--new-window",
            "",
        ] {
            assert!(
                parse(&args(&["spark", "--open-url", bad])).is_err(),
                "{bad}"
            );
            assert_eq!(
                LaunchAction::from_wire(&format!("open-url {bad}")),
                None,
                "{bad}"
            );
        }
        assert!(parse(&args(&["spark", "--open-url"])).is_err());
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL));
        assert_eq!(web_url(&long), None);
    }

    #[test]
    fn every_action_survives_the_trip_to_the_running_instance() {
        for action in [
            LaunchAction::NewWindow,
            LaunchAction::NewPrivateWindow,
            LaunchAction::OpenUrl("https://example.com/a?b=c%20d".into()),
        ] {
            let line = action.to_wire();
            assert!(!line.contains('\n'));
            assert_eq!(LaunchAction::from_wire(&line), Some(action));
        }
        assert_eq!(LaunchAction::from_wire("quit"), None);
    }
}
