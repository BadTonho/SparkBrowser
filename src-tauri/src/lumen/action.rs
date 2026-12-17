//! Input sent by the interface to an open Lumen view.
use lumen_webview::{KeyCode, MouseButton, WindowEvent};
use serde::Deserialize;

const MAX_TEXT_CHARS: usize = 64;
/// A hidden or stalled view must not make the page catch up on minutes of timers at once.
const MAX_TICK_MS: u64 = 1_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LumenAction {
    Click {
        x: f32,
        y: f32,
    },
    Hover {
        x: f32,
        y: f32,
    },
    Scroll {
        delta_x: f32,
        delta_y: f32,
    },
    Resize {
        width: u32,
        height: u32,
    },
    Key {
        key: String,
        shift: bool,
        control: bool,
    },
    Text {
        text: String,
    },
    Tick {
        elapsed_ms: u64,
    },
    Back,
    Forward,
    Reload,
}

/// Maps the DOM `KeyboardEvent.key` names that Lumen understands.
fn key_code(name: &str) -> Option<KeyCode> {
    Some(match name {
        "ArrowUp" => KeyCode::Up,
        "ArrowDown" => KeyCode::Down,
        "ArrowLeft" => KeyCode::Left,
        "ArrowRight" => KeyCode::Right,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        "Tab" => KeyCode::Tab,
        "Enter" => KeyCode::Enter,
        " " => KeyCode::Space,
        _ => return None,
    })
}

pub fn key_event(name: &str, shift: bool, control: bool) -> Result<WindowEvent, String> {
    let key = key_code(name).ok_or("lumen.invalid_input")?;
    Ok(if shift || control {
        WindowEvent::ModifiedKeyDown {
            key,
            shift,
            control,
        }
    } else {
        WindowEvent::KeyDown { key, alt: false }
    })
}

pub fn text_events(text: &str) -> Result<Vec<WindowEvent>, String> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err("lumen.invalid_input".into());
    }
    Ok(text
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| WindowEvent::TextInput { ch })
        .collect())
}

pub fn click_events(x: f32, y: f32) -> [WindowEvent; 3] {
    let button = MouseButton::Left;
    [
        WindowEvent::MouseMove { x, y },
        WindowEvent::MouseDown { x, y, button },
        WindowEvent::MouseUp { x, y, button },
    ]
}

pub fn tick_ms(elapsed_ms: u64) -> u64 {
    elapsed_ms.min(MAX_TICK_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_engine_events_and_unknown_keys_are_refused() {
        assert_eq!(
            key_event("Enter", false, false),
            Ok(WindowEvent::KeyDown {
                key: KeyCode::Enter,
                alt: false
            })
        );
        assert_eq!(
            key_event("ArrowLeft", true, false),
            Ok(WindowEvent::ModifiedKeyDown {
                key: KeyCode::Left,
                shift: true,
                control: false
            })
        );
        assert!(key_event("F5", false, false).is_err());
    }

    #[test]
    fn text_keeps_accents_drops_controls_and_is_bounded() {
        assert_eq!(
            text_events("ã\n").unwrap(),
            [WindowEvent::TextInput { ch: 'ã' }]
        );
        assert!(text_events(&"a".repeat(MAX_TEXT_CHARS + 1)).is_err());
        assert_eq!(tick_ms(60_000), MAX_TICK_MS);
    }
}
