//! Messages from the autofill surfaces. Their page cannot call commands, so it navigates to
//! `spark-internal://autofill-popup/action` with the token it was given. Every action is checked
//! against the session of that surface: the right token, a newer sequence, an action that fits what
//! is shown and, for clicks, a surface that has been visible in place long enough.
use super::{AutofillPopup, Content, Session, Surface};
use serde::Deserialize;
use std::time::Instant;
use tauri::{AppHandle, Manager, Url};

const MAX_HEIGHT: f64 = 2_000.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    height: f64,
}

#[derive(Debug, PartialEq)]
enum Request {
    Resize(f64),
    /// The pointer went down on the surface (a click follows).
    Press,
    Choose(String),
    Unlock,
    Save,
    NotNow,
    Close,
}

/// Which actions fit what the surface shows. Clicks are refused until it has stayed in place.
fn classify(payload: &Payload, session: &Session, now: Instant) -> Option<Request> {
    let clicked = session.clickable(now);
    match (payload.action.as_str(), &session.content) {
        ("resize", _) if payload.height > 0.0 && payload.height <= MAX_HEIGHT => {
            Some(Request::Resize(payload.height))
        }
        ("press", _) => Some(Request::Press),
        ("close", _) => Some(Request::Close),
        ("choose", Content::Items(ids)) if clicked && ids.contains(&payload.id) => {
            Some(Request::Choose(payload.id.clone()))
        }
        ("unlock", Content::Locked { hello: true }) if clicked => Some(Request::Unlock),
        ("save", Content::Question) if clicked => Some(Request::Save),
        ("not-now", Content::Question) if clicked => Some(Request::NotNow),
        _ => None,
    }
}

/// Fills the page with an item the person picked from the list.
pub(super) fn pick(app: &AppHandle, session: Session, id: String) {
    super::dismiss(app, Surface::List, Some(&session.tab_label));
    refocus(app, &session.tab_label);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = crate::autofill::choose(
            &app,
            &session.tab_label,
            &session.bridge_token,
            &session.document,
            session.kind,
            &id,
        )
        .await
        {
            crate::autofill::report("could not fill the page", &error);
        }
    });
}

/// Gives the keyboard back to the page, so typing goes on in its field.
fn refocus(app: &AppHandle, tab_label: &str) {
    if let Some(view) = app.get_webview(tab_label) {
        crate::error_log::ignored(view.set_focus());
    }
}

pub(super) fn navigation(app: &AppHandle, surface: Surface, url: &Url) {
    if url.scheme() != "spark-internal" || url.host_str() != Some("autofill-popup") {
        return;
    }
    // The surface's own page loaded: it carries no token yet, and only gets what it should show.
    if url.path() == "/ready" {
        super::loaded(app, surface);
        return;
    }
    if url.path() != "/action" {
        return;
    }
    let Some(parameters) = crate::security::bridge::query(url, &["token", "sequence", "payload"])
    else {
        return;
    };
    let (Some(sequence), Some(payload)) = (
        parameters
            .get("sequence")
            .and_then(|value| value.parse::<u64>().ok()),
        parameters
            .get("payload")
            .and_then(|value| serde_json::from_str::<Payload>(value).ok()),
    ) else {
        return;
    };
    let now = Instant::now();
    let session = {
        let popup = app.state::<AutofillPopup>();
        let Ok(mut slot) = popup.slot(surface).lock() else {
            return;
        };
        let Some(session) = slot.as_mut() else {
            return;
        };
        if parameters.get("token") != Some(&session.token) || sequence <= session.sequence {
            return;
        }
        session.sequence = sequence;
        let Some(request) = classify(&payload, session, now) else {
            return;
        };
        match &request {
            Request::Resize(height) => session.height = Some(*height),
            Request::Press => session.pressed_at = Some(now),
            _ => {}
        }
        (session.clone(), request)
    };
    let (session, request) = session;
    match request {
        Request::Resize(_) | Request::Press => {
            if matches!(request, Request::Resize(_)) {
                // Placing asks the window for its scale, so it runs after this callback returns.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    crate::error_log::ignored(super::place(&app, surface));
                });
            }
        }
        Request::Choose(id) => pick(app, session, id),
        Request::Unlock => {
            super::dismiss(app, Surface::List, Some(&session.tab_label));
            refocus(app, &session.tab_label);
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::autofill::unlock(
                    &app,
                    &session.tab_label,
                    &session.bridge_token,
                    &session.document,
                    session.kind,
                )
                .await
                {
                    crate::autofill::report("could not unlock the vault from a page", &error);
                }
            });
        }
        Request::Save => {
            super::dismiss(app, Surface::Prompt, Some(&session.tab_label));
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::autofill::save::confirm(&app, &session.tab_label).await {
                    crate::autofill::report("could not save what was submitted", &error);
                }
            });
        }
        Request::NotNow => {
            super::dismiss(app, Surface::Prompt, Some(&session.tab_label));
            crate::autofill::save::dismiss(app, &session.tab_label);
        }
        Request::Close => {
            super::dismiss(app, surface, Some(&session.tab_label));
            if surface == Surface::List {
                refocus(app, &session.tab_label);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::MIN_VISIBLE;
    use super::*;
    use crate::autofill::Kind;

    fn session(content: Content, shown_at: Option<Instant>) -> Session {
        Session {
            token: "t".into(),
            sequence: 0,
            tab_label: "content-webview-1".into(),
            bridge_token: "b".into(),
            document: "d".into(),
            kind: Kind::Login,
            content,
            payload: serde_json::Value::Null,
            field: None,
            height: None,
            opened_at: Instant::now(),
            placed: None,
            shown_at,
            pressed_at: None,
            highlighted: None,
        }
    }

    fn payload(text: &str) -> Payload {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn only_shown_items_can_be_chosen_and_only_after_the_list_stayed_in_place() {
        let now = Instant::now();
        let shown = session(Content::Items(vec!["a1".into()]), Some(now));
        let choose = payload(r#"{"action":"choose","id":"a1"}"#);
        assert_eq!(classify(&choose, &shown, now), None, "just appeared");
        assert_eq!(
            classify(&choose, &shown, now + MIN_VISIBLE),
            Some(Request::Choose("a1".into()))
        );
        let other = payload(r#"{"action":"choose","id":"b2"}"#);
        assert_eq!(
            classify(&other, &shown, now + MIN_VISIBLE),
            None,
            "never shown"
        );
        let hidden = session(Content::Items(vec!["a1".into()]), None);
        assert_eq!(
            classify(&choose, &hidden, now + MIN_VISIBLE),
            None,
            "never visible"
        );
    }

    #[test]
    fn actions_must_fit_what_the_surface_shows() {
        let now = Instant::now();
        let later = now + MIN_VISIBLE;
        let question = session(Content::Question, Some(now));
        assert_eq!(
            classify(&payload(r#"{"action":"save"}"#), &question, later),
            Some(Request::Save)
        );
        assert_eq!(
            classify(&payload(r#"{"action":"save"}"#), &question, now),
            None
        );
        assert_eq!(
            classify(
                &payload(r#"{"action":"choose","id":"a1"}"#),
                &question,
                later
            ),
            None
        );
        let locked = session(Content::Locked { hello: false }, Some(now));
        assert_eq!(
            classify(&payload(r#"{"action":"unlock"}"#), &locked, later),
            None,
            "no Windows Hello"
        );
        let hello = session(Content::Locked { hello: true }, Some(now));
        assert_eq!(
            classify(&payload(r#"{"action":"unlock"}"#), &hello, later),
            Some(Request::Unlock)
        );
        assert_eq!(
            classify(&payload(r#"{"action":"resize","height":80}"#), &hello, now),
            Some(Request::Resize(80.0))
        );
        assert_eq!(
            classify(&payload(r#"{"action":"resize","height":-1}"#), &hello, now),
            None
        );
        assert!(serde_json::from_str::<Payload>(r#"{"action":"save","extra":1}"#).is_err());
    }
}
