//! Game mode: while a game is open, the browser gets out of its way.
//!
//! A watcher checks every few seconds, only while game mode is on, whether a game is open:
//!
//! - **Windows:** another program fills the screen (Windows' own "busy" or "Direct3D full screen" state, the one
//!   it uses to hold back notifications), or the program in front runs from a game folder (Steam, Epic, GOG, Riot,
//!   Xbox).
//! - **Linux:** a program runs from a Steam library's game folder. Another program filling the screen is not
//!   detected: Wayland does not tell other programs which window is in front.
//!
//! While a game is open the browser runs at a lower priority (Windows), its processor cap is at most
//! [`GAME_CPU_PERCENT`], and the main window is told (`game-mode-state`), so the interface tightens the memory
//! limit and turns performance mode on. Everything is undone when the game closes or game mode is turned off.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::AppHandle;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    pub fn detect() -> Result<Option<String>, String> {
        Ok(None)
    }
    pub fn set_lowered(_lowered: bool) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;

/// The processor share the pages may use while a game is open, unless the user's own limit is stricter.
pub const GAME_CPU_PERCENT: u8 = 25;
const CHECK_EVERY: Duration = Duration::from_secs(4);
const EVENT: &str = "game-mode-state";

static ENABLED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

/// What the main window receives when a game opens or closes.
#[derive(Clone, Debug, Serialize)]
struct GameState {
    active: bool,
    title: Option<String>,
}

/// Turns game mode on or off. Turning it off undoes what an open game changed.
pub fn set_enabled(app: &AppHandle, enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    if enabled && !STARTED.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("resources-game-watch".into())
            .spawn(move || watch(app))
        {
            STARTED.store(false, Ordering::SeqCst);
            crate::error_log::warn(&format!(
                "Game mode: could not start the game watcher: {error}"
            ));
        }
    }
}

/// The watcher. It lives as long as the browser once game mode was turned on; while game mode is off it only
/// sleeps, and the first pass after it is turned off undoes what a game had changed.
fn watch(app: AppHandle) {
    let mut current: Option<String> = None;
    // Failures are logged once until the next success, not on every pass.
    let mut detect_failed = false;
    loop {
        let found = if ENABLED.load(Ordering::SeqCst) {
            match platform::detect() {
                Ok(found) => {
                    detect_failed = false;
                    found
                }
                Err(error) => {
                    if !detect_failed {
                        crate::error_log::warn(&format!(
                            "Game mode: could not check whether a game is open: {error}"
                        ));
                    }
                    detect_failed = true;
                    // A failed check keeps the state it had: a game is not let go of because one look failed.
                    current.clone()
                }
            }
        } else {
            None
        };
        if found.is_some() != current.is_some() {
            change(&app, found.as_deref());
        } else if found.is_some() {
            // Processes the engine started since the last pass get the lower priority too.
            crate::error_log::ignored(platform::set_lowered(true));
        }
        current = found;
        std::thread::sleep(CHECK_EVERY);
    }
}

fn change(app: &AppHandle, game: Option<&str>) {
    let active = game.is_some();
    if let Err(error) = platform::set_lowered(active) {
        crate::error_log::warn(&format!(
            "Game mode: could not {} the browser's priority: {error}",
            if active { "lower" } else { "restore" }
        ));
    }
    let cap = if active { GAME_CPU_PERCENT } else { 0 };
    if let Err(error) = super::set_game_cpu_cap(app, cap) {
        crate::error_log::warn(&format!(
            "Game mode: could not {} the processor cap: {error}",
            if active { "apply" } else { "remove" }
        ));
    }
    // Not a failure: written so a slower browser can be explained by an open game.
    crate::error_log::report(
        crate::error_log::Level::Info,
        "game_mode",
        &match game {
            Some(title) => format!("{title} is open; the browser is saving resources"),
            None => "No game is open; the browser is back to normal".into(),
        },
        "",
    );
    crate::error_log::ignored(crate::security::emit_shell_to(
        app,
        "main",
        EVENT,
        GameState {
            active,
            title: game.map(str::to_owned),
        },
    ));
}

/// Folders that hold games, written lowercase with `/`. A program under one of them is a game.
const GAME_FOLDERS: &[&str] = &[
    "/steamapps/common/",
    "/epic games/",
    "/gog galaxy/games/",
    "/gog games/",
    "/riot games/",
    "/xboxgames/",
];

/// Programs under those folders that are not games: Wallpaper Engine, launchers, and Steam's runtimes.
const NOT_GAMES: &[&str] = &[
    "/steamapps/common/wallpaper_engine/",
    "/steamapps/common/steamworks shared/",
    "/steamapps/common/steamlinuxruntime",
    "/steamapps/common/proton",
    "/epic games/launcher/",
    "/epic games/epic online services/",
    "/riot games/riot client/",
];

/// Whether a program at `path` is a game, by the folder it runs from.
pub(crate) fn is_game_path(path: &str) -> bool {
    let normal = path.replace('\\', "/").to_lowercase();
    GAME_FOLDERS.iter().any(|folder| normal.contains(folder))
        && !NOT_GAMES.iter().any(|folder| normal.contains(folder))
}

/// The name a game is shown with: its program's name without the extension.
pub(crate) fn game_title(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name);
    if stem.is_empty() {
        "Game".into()
    } else {
        stem.to_owned()
    }
}
