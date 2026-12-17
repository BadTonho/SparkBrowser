//! Input sent by the interface to an open Lumen view, as commands of the runtime protocol.
use serde::Deserialize;

const MAX_TEXT_CHARS: usize = 64;
/// A hidden or stalled view must not make the page catch up on minutes of timers at once.
const MAX_TICK_MS: u64 = 1_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LumenAction {
    Click { x: f32, y: f32 },
    Hover { x: f32, y: f32 },
    Scroll { delta_x: f32, delta_y: f32 },
    Resize { width: u32, height: u32 },
    Key { key: String },
    Text { text: String },
    Tick { elapsed_ms: u64 },
    Back,
    Forward,
    Reload,
}

impl LumenAction {
    /// The runtime command, or an error for input it would not understand.
    pub fn command(&self) -> Result<String, String> {
        Ok(match self {
            Self::Click { x, y } => format!("click {x} {y}"),
            Self::Hover { x, y } => format!("hover {x} {y}"),
            Self::Scroll { delta_x, delta_y } => format!("scroll {delta_x} {delta_y}"),
            Self::Resize { width, height } => {
                let (width, height) = super::clamp_dimensions(*width, *height);
                format!("resize {width} {height}")
            }
            Self::Key { key } => format!("key {}", key_name(key).ok_or("lumen.invalid_input")?),
            Self::Text { text } => {
                if text.chars().count() > MAX_TEXT_CHARS {
                    return Err("lumen.invalid_input".into());
                }
                let typed: String = text.chars().filter(|ch| !ch.is_control()).collect();
                format!("text {typed}")
            }
            Self::Tick { elapsed_ms } => format!("tick {}", elapsed_ms.min(&MAX_TICK_MS)),
            Self::Back => "back".into(),
            Self::Forward => "forward".into(),
            Self::Reload => "reload".into(),
        })
    }
}

/// Maps the DOM `KeyboardEvent.key` names to those of the runtime.
fn key_name(name: &str) -> Option<&str> {
    Some(match name {
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        " " => "Space",
        "PageUp" | "PageDown" | "Home" | "End" | "Backspace" | "Delete" | "Tab" | "Enter" => name,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_becomes_one_command_and_cannot_smuggle_another() {
        let key = |key: &str| LumenAction::Key { key: key.into() }.command();
        assert_eq!(key("ArrowLeft").unwrap(), "key Left");
        assert_eq!(key(" ").unwrap(), "key Space");
        assert!(key("Enter 1").is_err());
        let text = |text: String| LumenAction::Text { text }.command();
        assert_eq!(text("olá \n".into()).unwrap(), "text olá ");
        assert!(text("a".repeat(MAX_TEXT_CHARS + 1)).is_err());
        assert_eq!(
            LumenAction::Tick { elapsed_ms: 60_000 }.command().unwrap(),
            "tick 1000"
        );
        assert_eq!(
            LumenAction::Click { x: 1.5, y: 2.0 }.command().unwrap(),
            "click 1.5 2"
        );
    }
}
