//! Lets the pointer pass through a small window drawn over the browser window.

/// Makes `window` ignore the mouse. It may still be hidden.
#[cfg(not(target_os = "linux"))]
pub(super) fn enable(window: &tauri::Window) -> Result<(), String> {
    window
        .set_ignore_cursor_events(true)
        .map_err(|e| e.to_string())
}

/// Makes `window` ignore the mouse. It may still be hidden.
///
/// On Linux the window library unwraps the native surface of the window while handling this
/// request, and a window that was never shown has none yet: the whole application aborts. The
/// window is therefore realized first, which creates the surface without showing anything.
#[cfg(target_os = "linux")]
pub(super) fn enable(window: &tauri::Window) -> Result<(), String> {
    use crate::isolate::MainThread as _;
    use gtk::prelude::WidgetExt as _;

    let target = window.clone();
    window
        .run_on_main_thread_isolated(move || {
            let enabled = target.gtk_window().and_then(|native| {
                native.realize();
                // Without a surface the request below would abort the application.
                if native.window().is_none() {
                    return Err(tauri::Error::WindowNotFound);
                }
                target.set_ignore_cursor_events(true)
            });
            if let Err(error) = enabled {
                crate::error_log::warn(&format!(
                    "click_through::enable: window {} still takes the mouse: {error}",
                    target.label()
                ));
            }
        })
        .map_err(|e| e.to_string())
}
