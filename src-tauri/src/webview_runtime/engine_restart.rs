//! Restarts Spark when the engine behind the interface is gone. Tabs are saved as they change, so
//! the new process brings them back. The times of earlier restarts are kept on disk: when the engine
//! keeps dying, Spark closes instead of restarting forever.
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const FILE: &str = "engine-restarts";
const WINDOW_SECONDS: u64 = 10 * 60;
const RESTARTS_PER_WINDOW: usize = 2;

/// Records a restart now, when one is still allowed.
fn allow(directory: &Path, now: u64) -> bool {
    let path: PathBuf = directory.join(FILE);
    let mut times: Vec<u64> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.parse().ok())
        .filter(|time| now.saturating_sub(*time) < WINDOW_SECONDS)
        .collect();
    if times.len() >= RESTARTS_PER_WINDOW {
        return false;
    }
    times.push(now);
    let text: String = times.iter().map(|time| format!("{time}\n")).collect();
    // Without the record the limit cannot hold, so no record means no restart.
    match std::fs::create_dir_all(directory).and_then(|()| std::fs::write(&path, text)) {
        Ok(()) => true,
        Err(error) => {
            crate::error_log::warn(&format!("Could not record an engine restart: {error}"));
            false
        }
    }
}

pub fn restart(app: &AppHandle) -> Result<(), String> {
    let directory = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    if !allow(&directory, now) {
        crate::error_log::report(
            crate::error_log::Level::Critical,
            "webview-process",
            "The web engine keeps failing: Spark is closing instead of restarting again",
            "",
        );
        app.exit(1);
        return Ok(());
    }
    super::restart(app).inspect_err(|_| app.exit(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_are_limited_inside_the_window_and_allowed_again_after_it() {
        let directory = tempfile::tempdir().unwrap();
        assert!(allow(directory.path(), 1000));
        assert!(allow(directory.path(), 1001));
        assert!(!allow(directory.path(), 1002));
        assert!(allow(directory.path(), 1001 + WINDOW_SECONDS));
    }

    #[test]
    fn without_a_record_there_is_no_restart() {
        let directory = tempfile::tempdir().unwrap();
        let blocked = directory.path().join("file");
        std::fs::write(&blocked, "").unwrap();
        assert!(!allow(&blocked, 1000));
    }
}
