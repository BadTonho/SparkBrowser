//! Linux: a game is a program running from a Steam library's game folder (native games and the ones Proton runs,
//! whose Windows program lives there too). Wayland does not tell other programs which window is in front or
//! whether it fills the screen, so that is not checked.
//!
//! The priority is not lowered: a process cannot raise its own priority back without privileges, so the browser
//! would stay slower after the game closed.
use super::{game_title, is_game_path};

pub fn detect() -> Result<Option<String>, String> {
    let entries = std::fs::read_dir("/proc").map_err(|error| format!("/proc: {error}"))?;
    let own = std::process::id();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if pid == own {
            continue;
        }
        // Processes of other users, and ones that just ended, cannot be read: they are skipped.
        let Ok(target) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
            continue;
        };
        let path = target.to_string_lossy();
        if is_game_path(&path) {
            return Ok(Some(game_title(&path)));
        }
        // A Windows game under Proton runs as `wine64-preloader`; its program is the first argument.
        if let Ok(arguments) = std::fs::read(format!("/proc/{pid}/cmdline")) {
            if let Some(program) = arguments
                .split(|byte| *byte == 0)
                .map(String::from_utf8_lossy)
                .find(|argument| argument.to_lowercase().ends_with(".exe"))
            {
                if is_game_path(&program) {
                    return Ok(Some(game_title(&program)));
                }
            }
        }
    }
    Ok(None)
}

pub fn set_lowered(_lowered: bool) -> Result<(), String> {
    Ok(())
}
