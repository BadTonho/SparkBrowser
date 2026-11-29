use super::{current, Action, Panel, Popover, Settings};
use crate::state::browser_state::BrowserState;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Url};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DismissReason {
    Escape,
    Outside,
    Trigger,
    Blur,
}
#[derive(Clone, Deserialize, Serialize)]
pub(crate) enum TabKey {
    ArrowLeft,
    ArrowRight,
    Home,
    End,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum UiAction {
    Click {
        target: u32,
    },
    Submit {
        target: u32,
    },
    SearchBlur {
        target: u32,
    },
    ProfileCreate {
        target: u32,
        request: u32,
        packet: String,
    },
    Input {
        target: u32,
        value: String,
        checked: bool,
    },
    Change {
        target: u32,
        value: String,
        checked: bool,
    },
    Key {
        target: u32,
        key: TabKey,
    },
    Keyboard {
        target: u32,
        key: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
        meta: bool,
    },
    Mouse {
        target: u32,
        button: u8,
        ctrl: bool,
        alt: bool,
        shift: bool,
        meta: bool,
    },
    Dismiss {
        reason: DismissReason,
    },
}
impl UiAction {
    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::Click { target }
            | Self::Submit { target }
            | Self::SearchBlur { target }
            | Self::Key { target, .. } => *target > 0,
            Self::ProfileCreate {
                target,
                request,
                packet,
            } => {
                *target > 0
                    && if *request == 0 {
                        matches!(
                            packet.as_str(),
                            "photo-invalid" | "seal-failed" | "response-timeout"
                        )
                    } else {
                        (40..=90_000).contains(&packet.len())
                            && packet.bytes().all(|byte| {
                                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
                            })
                    }
            }
            Self::Keyboard { target, key, .. } => *target > 0 && key.len() <= 64,
            Self::Mouse { target, button, .. } => *target > 0 && (*button == 3 || *button == 4),
            Self::Input { target, value, .. } | Self::Change { target, value, .. } => {
                *target > 0 && value.len() <= 1_000_000
            }
            Self::Dismiss { .. } => true,
        }
    }
}

/// Only this packaged surface's callback can forward authenticated UI actions.
/// An opaque control handle never selects a native command or an arbitrary DOM selector.
pub(super) fn navigation<P: Panel>(app: &AppHandle, url: &Url) {
    if url.scheme() != "spark-internal"
        || url.host_str() != Some(P::HOST)
        || url.path() != "/action"
    {
        return;
    }
    let Some(parameters) = crate::security::bridge::query(url, &["token", "sequence", "payload"])
    else {
        return;
    };
    let query = |name: &str| parameters.get(name).cloned();
    let Some(sequence) = query("sequence").and_then(|value| value.parse::<u64>().ok()) else {
        return;
    };
    let Some(value) =
        query("payload").and_then(|value| serde_json::from_str::<UiAction>(&value).ok())
    else {
        return;
    };
    if !value.valid()
        || (matches!(
            value,
            UiAction::ProfileCreate { .. } | UiAction::SearchBlur { .. }
        ) && P::HOST != Settings::HOST)
    {
        return;
    }
    let service = app.state::<Popover<P>>();
    let Ok(mut inner) = service.0.lock() else {
        return;
    };
    let Some(session) = inner.session.as_mut() else {
        return;
    };
    if session.closing
        || query("token").as_deref() != Some(&session.token)
        || sequence <= session.sequence
        || !current(app, &app.state::<BrowserState>(), session)
    {
        return;
    }
    session.sequence = sequence;
    session.closing = matches!(value, UiAction::Dismiss { .. });
    let event = Action {
        session_id: session.id,
        sequence,
        action: value,
    };
    drop(inner);
    crate::error_log::ignored(crate::window::overlay_host::emit_to_host(
        app,
        P::LABEL,
        P::EVENT,
        event,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_typed_control_actions_are_accepted() {
        for value in [
            r#"{"kind":"invoke","command":"close_tab"}"#,
            r#"{"kind":"click","target":0}"#,
            r#"{"kind":"click","target":1,"command":"close_tab"}"#,
        ] {
            assert!(serde_json::from_str::<UiAction>(value).map_or(true, |v| !v.valid()));
        }
        assert!(
            serde_json::from_str::<UiAction>(r#"{"kind":"click","target":1}"#)
                .unwrap()
                .valid()
        );
    }
}
