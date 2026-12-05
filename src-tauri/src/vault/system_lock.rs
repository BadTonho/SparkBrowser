//! Locks the vault when the computer's session is locked (the Windows lock screen, a Linux screen
//! locker), next to the idle lock. The session is only looked at while the vault is open, every
//! [`CHECK_EVERY`], so a closed vault costs nothing.
//!
//! - **Windows:** the lock flag of this session (`WTSQuerySessionInformationW`, `WTSSessionInfoEx`).
//! - **Linux:** logind's `LockedHint` for this session (set by GNOME, KDE Plasma and other lockers that
//!   tell logind), then `org.freedesktop.ScreenSaver.GetActive` on the session bus (KDE, Xfce and
//!   others). Both are read through `loginctl` and `gdbus`; a system without them cannot tell, and the
//!   idle lock still applies.
use crate::error_log::{self, Level};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How often the session is looked at while the vault is open.
pub const CHECK_EVERY: Duration = Duration::from_secs(5);

/// Set after a failure was logged, so a check failing every few seconds is written once, until it
/// works again.
static FAILURE_LOGGED: AtomicBool = AtomicBool::new(false);
/// Set while a check runs, so a slow one never piles up behind the next.
static CHECKING: AtomicBool = AtomicBool::new(false);

/// Whether this computer's session is locked. False when it is not, and also when it cannot be told
/// (the failure is logged once).
pub async fn session_is_locked() -> bool {
    if CHECKING.swap(true, Ordering::AcqRel) {
        return false;
    }
    let outcome = tokio::time::timeout(
        CHECK_EVERY,
        tauri::async_runtime::spawn_blocking(platform::session_locked),
    )
    .await;
    CHECKING.store(false, Ordering::Release);
    let result = match outcome {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => Err(format!("the check stopped unexpectedly: {error}")),
        Err(_) => Err(format!(
            "the check did not finish within {}s",
            CHECK_EVERY.as_secs()
        )),
    };
    match result {
        Ok(locked) => {
            FAILURE_LOGGED.store(false, Ordering::Release);
            locked == Some(true)
        }
        Err(error) => {
            if !FAILURE_LOGGED.swap(true, Ordering::AcqRel) {
                error_log::report(
                    Level::Warning,
                    "vault",
                    "whether the computer is locked could not be read, so only the idle lock closes the vault",
                    &error,
                );
            }
            false
        }
    }
}

/// logind's answer to `loginctl show-session … --property=LockedHint --value`.
#[cfg(any(target_os = "linux", test))]
fn logind_says_locked(output: &str) -> Option<bool> {
    match output.trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// The screen saver's answer to `GetActive` as `gdbus` prints it: `(true,)` or `(false,)`.
#[cfg(any(target_os = "linux", test))]
fn screensaver_says_active(output: &str) -> Option<bool> {
    match output.trim() {
        "(true,)" => Some(true),
        "(false,)" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
mod platform {
    use windows::Win32::System::RemoteDesktop::{
        WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
        WTS_SESSIONSTATE_UNLOCK,
    };

    /// Ok(None) when Windows does not say (an unknown state).
    pub fn session_locked() -> Result<Option<bool>, String> {
        let mut buffer = windows::core::PWSTR::null();
        let mut bytes = 0u32;
        // SAFETY: both out pointers are valid locals; the buffer Windows allocates is freed below.
        unsafe {
            WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                WTS_CURRENT_SESSION,
                WTSSessionInfoEx,
                &mut buffer,
                &mut bytes,
            )
        }
        .map_err(|error| format!("WTSQuerySessionInformationW failed: {error}"))?;
        if buffer.is_null() {
            return Ok(None);
        }
        let flags = if bytes as usize >= std::mem::size_of::<WTSINFOEXW>() {
            // SAFETY: Windows returned at least one WTSINFOEXW, aligned by its own allocator.
            let info = unsafe { &*(buffer.0 as *const WTSINFOEXW) };
            // SAFETY: level 1 is the only member of the union, and the level says it is filled.
            if info.Level == 1 {
                Some(unsafe { info.Data.WTSInfoExLevel1.SessionFlags } as u32)
            } else {
                None
            }
        } else {
            None
        };
        // SAFETY: the buffer came from WTSQuerySessionInformationW and is not used after this.
        unsafe { WTSFreeMemory(buffer.0.cast()) };
        Ok(match flags {
            Some(WTS_SESSIONSTATE_LOCK) => Some(true),
            Some(WTS_SESSIONSTATE_UNLOCK) => Some(false),
            _ => None,
        })
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// Each helper program gets this long before it is stopped.
    const PROGRAM_LIMIT: Duration = Duration::from_secs(2);

    /// What a program printed, or Ok(None) when it is not installed or did not answer.
    fn output(program: &str, args: &[&str]) -> Result<Option<String>, String> {
        let mut child = match Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("starting {program} failed: {error}")),
        };
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < PROGRAM_LIMIT => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Ok(None) => {
                    crate::error_log::ignored(child.kill());
                    crate::error_log::ignored(child.wait());
                    return Err(format!(
                        "{program} did not answer within {}s",
                        PROGRAM_LIMIT.as_secs()
                    ));
                }
                Err(error) => return Err(format!("waiting for {program} failed: {error}")),
            }
        };
        if !status.success() {
            // No logind session or no screen saver on the bus: this way cannot tell.
            return Ok(None);
        }
        let mut text = String::new();
        if let Some(mut stdout) = child.stdout.take() {
            stdout
                .read_to_string(&mut text)
                .map_err(|error| format!("reading what {program} printed failed: {error}"))?;
        }
        Ok(Some(text))
    }

    /// This process's logind session: `XDG_SESSION_ID` when it looks like one, otherwise logind's own
    /// guess (`auto`).
    fn session() -> String {
        std::env::var("XDG_SESSION_ID")
            .ok()
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 64
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
            .unwrap_or_else(|| "auto".into())
    }

    pub fn session_locked() -> Result<Option<bool>, String> {
        let session = session();
        let logind = output(
            "loginctl",
            &["show-session", &session, "--property=LockedHint", "--value"],
        )?
        .and_then(|text| super::logind_says_locked(&text));
        if logind == Some(true) {
            return Ok(Some(true));
        }
        let screensaver = output(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.freedesktop.ScreenSaver",
                "--object-path",
                "/org/freedesktop/ScreenSaver",
                "--method",
                "org.freedesktop.ScreenSaver.GetActive",
            ],
        )?
        .and_then(|text| super::screensaver_says_active(&text));
        Ok(match (logind, screensaver) {
            (_, Some(true)) => Some(true),
            (Some(false), _) | (_, Some(false)) => Some(false),
            _ => None,
        })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    pub fn session_locked() -> Result<Option<bool>, String> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_of_logind_and_the_screen_saver_are_read_strictly() {
        assert_eq!(logind_says_locked("yes\n"), Some(true));
        assert_eq!(logind_says_locked("no\n"), Some(false));
        assert_eq!(logind_says_locked(""), None);
        assert_eq!(logind_says_locked("LockedHint=yes"), None);
        assert_eq!(screensaver_says_active("(true,)\n"), Some(true));
        assert_eq!(screensaver_says_active("(false,)\n"), Some(false));
        assert_eq!(screensaver_says_active("Error: no such name"), None);
    }

    /// Run in an unlocked desktop session: the answer must be "not locked", never an error.
    #[test]
    #[cfg(windows)]
    #[ignore = "needs an interactive, unlocked Windows session: run with --ignored"]
    fn an_open_windows_session_reads_as_not_locked() {
        assert_eq!(platform::session_locked(), Ok(Some(false)));
    }
}
