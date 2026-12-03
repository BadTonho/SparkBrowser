//! Messages from the card's page. It cannot call commands, so it navigates to
//! `spark-internal://error-card/action` with the token it was given.
use super::ErrorCard;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Url};

const MAX_HEIGHT: f64 = 10_000.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    height: f64,
}

#[derive(Clone, Serialize)]
struct ActionEvent {
    action: String,
    id: String,
}

#[derive(Debug, PartialEq)]
enum Request {
    Resize(f64),
    Forward,
}

fn classify(payload: &Payload) -> Option<Request> {
    match payload.action.as_str() {
        "resize" if payload.height > 0.0 && payload.height <= MAX_HEIGHT => {
            Some(Request::Resize(payload.height))
        }
        "auto-enable" | "auto-decline" => Some(Request::Forward),
        "toggle-details" | "toggle-send" | "form" | "github" | "dismiss"
            if !payload.id.is_empty() =>
        {
            Some(Request::Forward)
        }
        _ => None,
    }
}

pub(super) fn navigation(app: &AppHandle, window_id: &str, url: &Url) {
    if url.scheme() != "spark-internal"
        || url.host_str() != Some("error-card")
        || url.path() != "/action"
    {
        return;
    }
    let Some(parameters) = crate::security::bridge::query(url, &["token", "sequence", "payload"])
    else {
        return;
    };
    let Some(sequence) = parameters
        .get("sequence")
        .and_then(|value| value.parse::<u64>().ok())
    else {
        return;
    };
    let Some(payload) = parameters
        .get("payload")
        .and_then(|value| serde_json::from_str::<Payload>(value).ok())
    else {
        return;
    };
    let Some(request) = classify(&payload) else {
        return;
    };
    {
        let service = app.state::<ErrorCard>();
        let Ok(mut sessions) = service.0.lock() else {
            return;
        };
        let Some(session) = sessions.get_mut(window_id) else {
            return;
        };
        if parameters.get("token") != Some(&session.token) || sequence <= session.sequence {
            return;
        }
        session.sequence = sequence;
        if let Request::Resize(height) = request {
            session.height = Some(height);
        }
    }
    match request {
        Request::Resize(_) => {
            // Placing asks the window for its size, so it runs after this callback returns.
            let (app, window_id) = (app.clone(), window_id.to_string());
            tauri::async_runtime::spawn(async move {
                crate::error_log::ignored(super::place(&app, &window_id));
            });
        }
        Request::Forward => crate::error_log::ignored(crate::security::emit_shell_to(
            app,
            window_id,
            "error-card-action",
            ActionEvent {
                action: payload.action,
                id: payload.id,
            },
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(value: &str) -> Option<Request> {
        classify(&serde_json::from_str(value).unwrap())
    }

    #[test]
    fn only_the_card_actions_are_accepted() {
        assert_eq!(
            request(r#"{"action":"form","id":"error-0"}"#),
            Some(Request::Forward)
        );
        assert_eq!(
            request(r#"{"action":"resize","height":120}"#),
            Some(Request::Resize(120.0))
        );
        assert_eq!(request(r#"{"action":"form"}"#), None);
        assert_eq!(
            request(r#"{"action":"auto-enable"}"#),
            Some(Request::Forward)
        );
        assert_eq!(request(r#"{"action":"resize","height":-1}"#), None);
        assert_eq!(request(r#"{"action":"close-tab","id":"error-0"}"#), None);
    }
}
