//! Night light: a click-through veil over each browser window. Page content lives in native child
//! web views that cover the interface, so the veil is native too: it sits above everything the window
//! shows and never touches the pages. The interface decides colour and strength (it owns the
//! schedule); this module only keeps the last value and draws it.
use crate::isolate::MainThread as _;
#[cfg(windows)]
mod windows;

use crate::sync::Mutex;
use tauri::{AppHandle, Manager, Window, WindowEvent};

/// Above this the screen stops being readable, whatever the interface asks for.
pub const MAX_INTENSITY: u8 = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Veil {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    /// Percentage of the screen the colour covers; 0 hides the veil.
    pub intensity: u8,
}

#[derive(Default)]
pub struct NightLight {
    veil: Mutex<Veil>,
}

/// Reads a `#rrggbb` colour and limits the strength.
pub fn parse(color: &str, intensity: u8) -> Result<Veil, String> {
    let invalid = || "Invalid night light color".to_string();
    let digits = color
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(invalid)?;
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).map_err(|_| invalid());
    Ok(Veil {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
        intensity: intensity.min(MAX_INTENSITY),
    })
}

/// Keeps the new value and draws it on every browser window.
pub fn set(app: &AppHandle, veil: Veil) {
    let Some(service) = app.try_state::<NightLight>() else {
        return;
    };
    *crate::error_log::lock(&service.veil) = veil;
    for (label, window) in app.windows() {
        if crate::state::tab_model::is_window_label(&label) {
            sync(&window);
        }
    }
}

/// Draws the current veil over one browser window, following its place and size.
pub fn sync(window: &Window) {
    if !crate::state::tab_model::is_window_label(window.label()) {
        return;
    }
    let target = window.clone();
    // Native windows and widgets belong to the interface thread; on it, this runs right away.
    crate::error_log::ignored(window.run_on_main_thread_isolated(move || {
        let Some(service) = target.try_state::<NightLight>() else {
            return;
        };
        let latest = || *crate::error_log::lock(&service.veil);
        if let Err(error) = apply(&target, latest) {
            crate::error_log::warn(&format!(
                "Night light could not be drawn on {}: {error}",
                target.label()
            ));
        }
    }));
}

/// Keeps the veil in step with what happens to its window.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(
        event,
        WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Focused(_)
    ) {
        sync(window);
    }
}

#[cfg(windows)]
fn apply(window: &Window, latest: impl Fn() -> Veil) -> Result<(), String> {
    windows::apply(window, latest)
}

#[cfg(target_os = "linux")]
fn apply(window: &Window, latest: impl Fn() -> Veil) -> Result<(), String> {
    super::linux_layout::set_veil(window.label(), latest());
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn apply(_window: &Window, _latest: impl Fn() -> Veil) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_and_the_intensity_is_limited() {
        assert_eq!(
            parse("#Ff8000", 200),
            Ok(Veil {
                red: 255,
                green: 128,
                blue: 0,
                intensity: MAX_INTENSITY
            })
        );
        assert_eq!(parse("#000000", 0), Ok(Veil::default()));
    }

    #[test]
    fn malformed_colors_are_refused() {
        for color in [
            "", "000000", "#000", "#00000g", "#+10000", "#0000000", "red", "#ééé",
        ] {
            assert!(parse(color, 10).is_err(), "{color}");
        }
    }
}
