//! Windows: a game is the program in front when it fills the screen (Windows' own notification state says
//! "busy" or "Direct3D full screen") or when it runs from a game folder. While one is open the browser's
//! processes run below normal priority.
use super::{game_title, is_game_path};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
    SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
};

/// What Windows' notification state says about the program in front.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Screen {
    /// A Direct3D program has the screen to itself: almost always a game.
    Exclusive,
    /// A program is in full screen or presenting; it counts when its window covers its monitor.
    Busy,
    Normal,
}

pub(super) fn screen_of(state: QUERY_USER_NOTIFICATION_STATE) -> Screen {
    if state == QUNS_RUNNING_D3D_FULL_SCREEN {
        Screen::Exclusive
    } else if state == QUNS_BUSY {
        Screen::Busy
    } else {
        Screen::Normal
    }
}

fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        read.ok()?;
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// Whether the window covers the whole monitor it is on (borderless full screen included).
fn covers_monitor(window: HWND) -> bool {
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(window, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let screen = info.rcMonitor;
        rect.left <= screen.left
            && rect.top <= screen.top
            && rect.right >= screen.right
            && rect.bottom >= screen.bottom
    }
}

/// The game open in front, by its name; `None` when the program in front is not a game.
pub fn detect() -> Result<Option<String>, String> {
    let window = unsafe { GetForegroundWindow() };
    if window.0.is_null() {
        return Ok(None);
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    // The browser itself (a video in full screen, for one) is never a game.
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return Ok(None);
    }
    let path = image_path(pid);
    let screen =
        screen_of(unsafe { SHQueryUserNotificationState() }.map_err(|error| error.to_string())?);
    let full_screen = match screen {
        Screen::Exclusive => true,
        Screen::Busy => covers_monitor(window),
        Screen::Normal => false,
    };
    let from_game_folder = path.as_deref().is_some_and(is_game_path);
    if !full_screen && !from_game_folder {
        return Ok(None);
    }
    Ok(Some(
        path.as_deref().map_or_else(|| "Game".into(), game_title),
    ))
}

fn set_class(pid: Option<u32>, class: PROCESS_CREATION_FLAGS) -> Result<(), String> {
    unsafe {
        match pid {
            None => SetPriorityClass(GetCurrentProcess(), class).map_err(|error| error.to_string()),
            Some(pid) => {
                let process = OpenProcess(PROCESS_SET_INFORMATION, false, pid)
                    .map_err(|error| error.to_string())?;
                let result = SetPriorityClass(process, class).map_err(|error| error.to_string());
                let _ = CloseHandle(process);
                result
            }
        }
    }
}

/// Lowers (or restores) the priority of the browser and of every process of its web engine.
pub fn set_lowered(lowered: bool) -> Result<(), String> {
    let class = if lowered {
        BELOW_NORMAL_PRIORITY_CLASS
    } else {
        NORMAL_PRIORITY_CLASS
    };
    let mut failed = Vec::new();
    if let Err(error) = set_class(None, class) {
        failed.push(format!("browser: {error}"));
    }
    for pid in crate::resources::windows::descendants() {
        // A process can end between the listing and this call; only the browser itself must succeed.
        crate::error_log::ignored(set_class(Some(pid), class));
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}
