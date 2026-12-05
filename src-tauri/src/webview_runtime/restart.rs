//! Restart only the current executable, after the protected shutdown checkpoint.
//! The child waits for the previous process so the existing profile lock remains exclusive.
use tauri::{AppHandle, Manager};

const PARENT: &str = "--spark-runtime-restart-parent";

/// Starts Spark again, told to wait until this process has ended. The executable is the one the person
/// started: inside an AppImage that is the AppImage file (`$APPIMAGE`), not the binary in its temporary
/// mount, which disappears with this process (and, after an update, is still the old version).
fn spawn_successor(app: &AppHandle) -> Result<(), String> {
    let executable =
        tauri::process::current_binary(&app.env()).map_err(|_| "runtime.restart_failed")?;
    let mut args = Vec::new();
    let mut original = std::env::args_os().skip(1);
    while let Some(arg) = original.next() {
        if arg == PARENT {
            original.next();
        } else {
            args.push(arg);
        }
    }
    std::process::Command::new(executable)
        .args(args)
        .arg(PARENT)
        .arg(std::process::id().to_string())
        .spawn()
        .map(|_| ())
        .map_err(|_| "runtime.restart_failed".to_string())
}

pub(super) fn launch(app: &AppHandle) -> Result<(), String> {
    spawn_successor(app)?;
    app.exit(0);
    Ok(())
}

/// Opens the updated Spark and ends this process at once. For an update that replaced the AppImage:
/// the caller has already saved everything and run the exit clean-up, so the usual exit path (which
/// would save again into a profile the new process is about to open) is skipped.
#[cfg(target_os = "linux")]
pub fn relaunch_after_update(app: &AppHandle) -> Result<std::convert::Infallible, String> {
    spawn_successor(app)?;
    std::process::exit(0)
}

pub fn wait_for_parent() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let Some(index) = args.iter().position(|arg| arg == PARENT) else {
        return Ok(());
    };
    let pid = args
        .get(index + 1)
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|pid| *pid > 0 && *pid != std::process::id())
        .ok_or("runtime.restart_failed")?;
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
            fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
            fn CloseHandle(handle: *mut c_void) -> i32;
            fn GetLastError() -> u32;
        }
        unsafe {
            let handle = OpenProcess(0x00100000, 0, pid);
            if handle.is_null() {
                return if GetLastError() == 87 {
                    Ok(())
                } else {
                    Err("runtime.restart_failed".into())
                };
            }
            let result = WaitForSingleObject(handle, 15_000);
            CloseHandle(handle);
            if result != 0 {
                return Err("runtime.restart_failed".into());
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        // The previous process still holds the profile and answers "open a window" requests until
        // it has ended: start only after it is gone.
        let alive = std::path::PathBuf::from(format!("/proc/{pid}"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while alive.exists() {
            if std::time::Instant::now() >= deadline {
                return Err("runtime.restart_failed".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = pid;
    Ok(())
}
