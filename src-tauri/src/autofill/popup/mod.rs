//! The autofill list and the "save this?" question, drawn by the browser over the page.
//!
//! They used to live inside the page, where the page could cover them with a decoy, make them
//! invisible or move them under the pointer, so a click the person meant for the page picked a card
//! or saved a password. Now each is a small web view of the browser above the page: the page cannot
//! draw over it, read it or click it. The page script only says where the focused field is and which
//! keys were pressed in it; what is chosen comes from a click in this web view.
//!
//! Rules this module keeps:
//! - a click is only accepted once the surface has been visible, in the same place, for
//!   `MIN_VISIBLE` (a surface that just appeared or moved under the pointer cannot be clicked);
//! - an id is only accepted when it is one of the items shown, and is checked again by `autofill`;
//! - a surface belongs to one tab, document and page; it closes when the tab is hidden or replaced.
mod bridge;
pub mod placement;

use super::Kind;
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use placement::{Field, Rect};
use std::time::{Duration, Instant};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl};

pub const LIST_LABEL: &str = "autofill-list-webview";
pub const PROMPT_LABEL: &str = "autofill-prompt-webview";
/// How long a surface must have been visible, in the same place, before a click on it counts.
pub const MIN_VISIBLE: Duration = Duration::from_millis(500);
/// A click on the list takes the focus from the page, and so can creating its web view; the page
/// then reports a blur. A blur this close to either is not the person leaving the field.
const PRESS_GRACE: Duration = Duration::from_millis(1000);
const BLUR_DELAY: Duration = Duration::from_millis(250);
/// Height before the surface reports how tall its content is. It stays hidden until then.
const INITIAL_HEIGHT: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    List,
    Prompt,
}

impl Surface {
    pub fn label(self) -> &'static str {
        match self {
            Self::List => LIST_LABEL,
            Self::Prompt => PROMPT_LABEL,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Prompt => "prompt",
        }
    }
    /// The packaged document of the surface; the query tells the two web views apart.
    fn document(self) -> &'static str {
        match self {
            Self::List => "/autofill-popup.html?surface=list",
            Self::Prompt => "/autofill-popup.html?surface=prompt",
        }
    }
}

/// What the list shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Items to pick from (ids, in the order shown).
    Items(Vec<String>),
    /// The vault is locked; `hello` offers to unlock it with Windows Hello.
    Locked { hello: bool },
    /// The "save this?" question.
    Question,
}

#[derive(Clone)]
struct Session {
    token: String,
    sequence: u64,
    /// The content web view (tab) the surface belongs to, and that tab's bridge token.
    tab_label: String,
    bridge_token: String,
    document: String,
    kind: Kind,
    content: Content,
    /// What the surface shows, sent again when its page (re)loads.
    payload: serde_json::Value,
    field: Option<Field>,
    height: Option<f64>,
    /// When it was asked for: a blur right after is the surface being created, not the person leaving.
    opened_at: Instant,
    /// Where it is shown, and since when: a move restarts the clock.
    placed: Option<Rect>,
    shown_at: Option<Instant>,
    pressed_at: Option<Instant>,
    /// The item chosen with the arrow keys, if any.
    highlighted: Option<usize>,
}

impl Session {
    fn clickable(&self, now: Instant) -> bool {
        self.shown_at
            .is_some_and(|since| now.saturating_duration_since(since) >= MIN_VISIBLE)
    }
}

#[derive(Default)]
pub struct AutofillPopup {
    list: Mutex<Option<Session>>,
    prompt: Mutex<Option<Session>>,
}

impl AutofillPopup {
    fn slot(&self, surface: Surface) -> &Mutex<Option<Session>> {
        match surface {
            Surface::List => &self.list,
            Surface::Prompt => &self.prompt,
        }
    }
    fn session(&self, surface: Surface) -> Option<Session> {
        self.slot(surface).lock().ok()?.clone()
    }
    fn update(&self, surface: Surface, change: impl FnOnce(&mut Session)) {
        if let Ok(mut slot) = self.slot(surface).lock() {
            if let Some(session) = slot.as_mut() {
                change(session);
            }
        }
    }
    /// Takes the session away when `tab_label` (or any tab, when None) owns it.
    fn take(&self, surface: Surface, tab_label: Option<&str>) -> Option<Session> {
        let mut slot = self.slot(surface).lock().ok()?;
        if tab_label.is_some_and(|label| slot.as_ref().is_some_and(|s| s.tab_label != label)) {
            return None;
        }
        slot.take()
    }
}

fn tab_id(label: &str) -> Option<&str> {
    label.strip_prefix("content-webview-")
}

/// The window that shows the tab and where its pane is, when the tab is visible.
fn pane_of(app: &AppHandle, tab_label: &str) -> Option<(String, Rect)> {
    let tab = tab_id(tab_label)?;
    let state = app.try_state::<BrowserState>()?;
    let window_id = state.window_of_tab(tab).ok()?;
    let panes = crate::window::viewport::visible_bounds_in(&state, &window_id).ok()?;
    let (_, bounds) = panes.into_iter().find(|(id, _)| id == tab)?;
    (bounds.width > 0.0 && bounds.height > 0.0).then_some((
        window_id,
        Rect {
            x: bounds.x,
            y: bounds.y,
            width: (bounds.width - bounds.right_inset).max(1.0),
            height: bounds.height,
        },
    ))
}

fn ensure_webview(app: &AppHandle, surface: Surface, window_id: &str) -> Result<(), String> {
    let label = surface.label();
    if crate::window::overlay_host::reuse(app, label, window_id) {
        return Ok(());
    }
    let window = app.get_window(window_id).ok_or("windows.not_found")?;
    let document = app
        .get_webview(window_id)
        .ok_or("Browser shell not found")?
        .url()
        .map_err(|e| e.to_string())?
        .join(surface.document())
        .map_err(|e| e.to_string())?;
    let callback_app = app.clone();
    let view = window
        .add_child(
            crate::window::create_webview_builder(label, WebviewUrl::External(document.clone()))
                .transparent(true)
                .focused(false)
                .on_navigation(crate::isolate::navigation(move |url| {
                    if url.scheme() == "spark-internal" {
                        bridge::navigation(&callback_app, surface, url);
                        return false;
                    }
                    crate::security::documents::same_document(url, &document)
                })),
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(placement::LIST_WIDTH, INITIAL_HEIGHT),
        )
        .map_err(|e| e.to_string())?;
    crate::security::harden(app, &view, true)?;
    view.hide().map_err(|e| e.to_string())
}

fn hide_view(app: &AppHandle, surface: Surface) {
    if let Some(view) = app.get_webview(surface.label()) {
        crate::error_log::ignored(view.hide());
    }
}

/// How long a closed surface keeps its web view: forms are often filled one field after another.
const RETAIN: Duration = Duration::from_secs(120);

/// Gives a closed surface's web view back after a while. Surfaces can be opened from the interface
/// thread, so the release does not take the creation lock; it asks again, on that thread, whether the
/// surface is open before closing it.
fn release_later(app: &AppHandle, surface: Surface) {
    crate::window::overlay_idle::schedule(
        app,
        surface.label(),
        RETAIN,
        crate::window::overlay_idle::Creation::Free,
        move |app| {
            app.try_state::<AutofillPopup>().is_some_and(|popup| {
                popup
                    .slot(surface)
                    .lock()
                    .map_or(true, |slot| slot.is_some())
            })
        },
    );
}

/// Puts a surface where it belongs, or hides it when its tab is not visible. Nothing is held locked
/// while the window is asked for its scale.
fn place(app: &AppHandle, surface: Surface) -> Result<(), String> {
    let Some(session) = app.state::<AutofillPopup>().session(surface) else {
        return Ok(());
    };
    let Some(height) = session.height else {
        return Ok(());
    };
    let Some(view) = app.get_webview(surface.label()) else {
        return Ok(());
    };
    let Some((window_id, pane)) = pane_of(app, &session.tab_label) else {
        if surface == Surface::List {
            dismiss(app, surface, None);
        } else {
            hide_view(app, surface);
        }
        return Ok(());
    };
    if view.window().label() != window_id {
        // The tab moved to another window: the surface is not there.
        dismiss(app, surface, None);
        return Ok(());
    }
    let rect = match surface {
        Surface::List => {
            let Some(field) = session.field else {
                dismiss(app, surface, None);
                return Ok(());
            };
            let scale = view.window().scale_factor().map_err(|e| e.to_string())?;
            match placement::list(pane, field, scale, height) {
                Some(rect) => rect,
                None => {
                    dismiss(app, surface, None);
                    return Ok(());
                }
            }
        }
        Surface::Prompt => placement::prompt(pane, height),
    };
    #[cfg(target_os = "linux")]
    crate::window::linux_layout::update_bounds(
        app,
        surface.label(),
        rect.x as i32,
        rect.y as i32,
        rect.width as i32,
        rect.height as i32,
        true,
    )?;
    #[cfg(not(target_os = "linux"))]
    view.set_bounds(tauri::Rect {
        position: LogicalPosition::new(rect.x, rect.y).into(),
        size: LogicalSize::new(rect.width, rect.height).into(),
    })
    .map_err(|e| e.to_string())?;
    crate::window::show_overlay_webview(&view)?;
    let now = Instant::now();
    app.state::<AutofillPopup>().update(surface, |current| {
        if current.token == session.token && current.placed != Some(rect) {
            current.placed = Some(rect);
            current.shown_at = Some(now);
        }
    });
    Ok(())
}

/// Shows `payload` in a surface for one tab. Creating the web view waits for the interface thread,
/// so this runs from a background task.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    app: &AppHandle,
    surface: Surface,
    tab_label: &str,
    bridge_token: &str,
    document: &str,
    kind: Kind,
    field: Option<Field>,
    content: Content,
    mut payload: serde_json::Value,
) -> Result<(), String> {
    let Some((window_id, _)) = pane_of(app, tab_label) else {
        return Ok(());
    };
    let popup = app.state::<AutofillPopup>();
    // The same field asking again (focus, then click) keeps its token: the surface may not have
    // loaded the first payload yet, and a new token would make it refuse its own answer.
    let previous = popup
        .session(surface)
        .filter(|s| s.tab_label == tab_label && s.document == document && s.kind == kind);
    let (token, sequence, opened_at) = previous.map_or_else(
        || {
            (
                crate::window::webview_manager::create_internal_bridge_token(),
                0,
                Instant::now(),
            )
        },
        |s| (s.token, s.sequence, s.opened_at),
    );
    payload["token"] = token.clone().into();
    payload["surface"] = surface.name().into();
    let session = Session {
        token,
        sequence,
        tab_label: tab_label.to_string(),
        bridge_token: bridge_token.to_string(),
        document: document.to_string(),
        kind,
        content,
        payload: payload.clone(),
        field,
        height: None,
        opened_at,
        placed: None,
        shown_at: None,
        pressed_at: None,
        highlighted: None,
    };
    if let Ok(mut slot) = popup.slot(surface).lock() {
        *slot = Some(session);
    }
    let result = (|| {
        let created = app.get_webview(surface.label()).is_none();
        ensure_webview(app, surface, &window_id)?;
        let view = app
            .get_webview(surface.label())
            .ok_or("Autofill popup WebView not found")?;
        // The surface waits hidden until it reports its height (see `bridge`).
        view.hide().map_err(|e| e.to_string())?;
        if created {
            // A new web view may take the keyboard: give it back to the page. Its page asks for
            // the payload once it has loaded (`bridge`), so nothing is sent to it yet.
            if let Some(tab) = app.get_webview(tab_label) {
                crate::error_log::ignored(tab.set_focus());
            }
            return Ok(());
        }
        deliver(&view, &payload)
    })();
    if result.is_err() {
        dismiss(app, surface, None);
    }
    result
}

/// Hands a payload to the surface's page, waiting for its script if it is still loading.
fn deliver(view: &tauri::Webview, payload: &serde_json::Value) -> Result<(), String> {
    view.eval(format!("(() => {{ const payload = {payload}; let attempts = 0; const update = () => {{ if (window.__sparkSetAutofillPopup) window.__sparkSetAutofillPopup(payload); else if (++attempts < 120) setTimeout(update, 16); }}; update(); }})();"))
        .map_err(|e| e.to_string())
}

/// The surface's page loaded (or reloaded): it gets what it should show.
fn loaded(app: &AppHandle, surface: Surface) {
    let Some(session) = app.state::<AutofillPopup>().session(surface) else {
        return;
    };
    if let Some(view) = app.get_webview(surface.label()) {
        if let Err(error) = deliver(&view, &session.payload) {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "autofill",
                "the autofill list or save question could not be filled in",
                &error,
            );
        }
    }
}

/// Closes a surface (only when it belongs to `tab_label`, if one is given).
pub fn dismiss(app: &AppHandle, surface: Surface, tab_label: Option<&str>) {
    let Some(popup) = app.try_state::<AutofillPopup>() else {
        return;
    };
    let Some(session) = popup.take(surface, tab_label) else {
        return;
    };
    hide_view(app, surface);
    release_later(app, surface);
    if surface == Surface::List {
        super::send(
            app,
            &session.tab_label,
            &session.bridge_token,
            &serde_json::json!({ "op": "list", "open": false }),
        );
    }
}

/// Closes both surfaces of a tab whose web view closed or was rebuilt.
pub fn forget_view(app: &AppHandle, tab_label: &str) {
    dismiss(app, Surface::List, Some(tab_label));
    dismiss(app, Surface::Prompt, Some(tab_label));
}

/// Keeps both surfaces over their field and pane after the window, the tabs or the panes changed.
fn sync(app: &AppHandle) -> Result<(), String> {
    place(app, Surface::List)?;
    place(app, Surface::Prompt)
}

/// `sync` from a background task: placing asks the window for its scale, and callers may be on the
/// interface thread or hold browser state.
pub fn sync_later(app: &AppHandle) {
    let Some(popup) = app.try_state::<AutofillPopup>() else {
        return;
    };
    if popup.session(Surface::List).is_none() && popup.session(Surface::Prompt).is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = sync(&app) {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "autofill",
                "the autofill list or save question could not follow the page",
                &error,
            );
        }
    });
}

/// The list currently shown for a tab and document, if any.
fn list_of(app: &AppHandle, tab_label: &str, document: &str) -> Option<Session> {
    app.state::<AutofillPopup>()
        .session(Surface::List)
        .filter(|s| s.tab_label == tab_label && s.document == document)
}

/// The person left the field. A blur caused by a click on the list itself is ignored.
pub(super) fn blurred(app: &AppHandle, tab_label: &str, document: &str) {
    if list_of(app, tab_label, document).is_none() {
        return;
    }
    let (app, tab_label) = (app.clone(), tab_label.to_string());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(BLUR_DELAY).await;
        let excused = app
            .state::<AutofillPopup>()
            .session(Surface::List)
            .is_some_and(|s| {
                s.opened_at.elapsed() <= PRESS_GRACE
                    || s.pressed_at.is_some_and(|at| at.elapsed() <= PRESS_GRACE)
            });
        if !excused {
            dismiss(&app, Surface::List, Some(&tab_label));
        }
    });
}

/// What a key pressed in the field does to the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Down,
    Up,
    Enter,
    Escape,
}

impl Key {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "down" => Some(Self::Down),
            "up" => Some(Self::Up),
            "enter" => Some(Self::Enter),
            "escape" => Some(Self::Escape),
            _ => None,
        }
    }
}

/// The next highlighted item after an arrow key, wrapping around.
fn step(current: Option<usize>, count: usize, key: Key) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (current, key) {
        (None, Key::Up) => count - 1,
        (None, _) => 0,
        (Some(index), Key::Down) => (index + 1) % count,
        (Some(index), Key::Up) => (index + count - 1) % count,
        (Some(index), _) => index,
    })
}

/// A key pressed (for real) in the field the list belongs to.
pub(super) fn key(app: &AppHandle, tab_label: &str, document: &str, key: Key) {
    let Some(session) = list_of(app, tab_label, document) else {
        return;
    };
    match key {
        Key::Escape => dismiss(app, Surface::List, Some(tab_label)),
        Key::Down | Key::Up => {
            let Content::Items(ids) = &session.content else {
                return;
            };
            let next = step(session.highlighted, ids.len(), key);
            app.state::<AutofillPopup>()
                .update(Surface::List, |s| s.highlighted = next);
            if let (Some(view), Some(index)) = (app.get_webview(LIST_LABEL), next) {
                crate::error_log::ignored(
                    view.eval(format!("window.__sparkAutofillHighlight?.({index});")),
                );
            }
            super::send(
                app,
                tab_label,
                &session.bridge_token,
                &serde_json::json!({ "op": "list", "open": true, "active": next.is_some() }),
            );
        }
        Key::Enter => {
            let (Content::Items(ids), Some(index)) = (&session.content, session.highlighted) else {
                return;
            };
            if !session.clickable(Instant::now()) {
                return;
            }
            if let Some(id) = ids.get(index).cloned() {
                bridge::pick(app, session, id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_wrap_around_the_items() {
        assert_eq!(step(None, 3, Key::Down), Some(0));
        assert_eq!(step(None, 3, Key::Up), Some(2));
        assert_eq!(step(Some(2), 3, Key::Down), Some(0));
        assert_eq!(step(Some(0), 3, Key::Up), Some(2));
        assert_eq!(step(Some(1), 3, Key::Enter), Some(1));
        assert_eq!(step(None, 0, Key::Down), None);
    }

    #[test]
    fn a_surface_is_clickable_only_after_it_stayed_visible_in_place() {
        let now = Instant::now();
        let mut session = Session {
            token: "t".into(),
            sequence: 0,
            tab_label: "content-webview-1".into(),
            bridge_token: "b".into(),
            document: "d".into(),
            kind: Kind::Login,
            content: Content::Items(vec!["a".into()]),
            payload: serde_json::Value::Null,
            field: None,
            height: Some(40.0),
            opened_at: now,
            placed: None,
            shown_at: None,
            pressed_at: None,
            highlighted: None,
        };
        assert!(!session.clickable(now), "never shown");
        session.shown_at = Some(now);
        assert!(
            !session.clickable(now + Duration::from_millis(100)),
            "just appeared"
        );
        assert!(session.clickable(now + MIN_VISIBLE));
    }

    #[test]
    fn a_session_is_only_taken_by_its_own_tab() {
        let popup = AutofillPopup::default();
        *popup.list.lock().unwrap() = Some(Session {
            token: "t".into(),
            sequence: 0,
            tab_label: "content-webview-1".into(),
            bridge_token: "b".into(),
            document: "d".into(),
            kind: Kind::Card,
            content: Content::Locked { hello: false },
            payload: serde_json::Value::Null,
            field: None,
            height: None,
            opened_at: Instant::now(),
            placed: None,
            shown_at: None,
            pressed_at: None,
            highlighted: None,
        });
        assert!(popup
            .take(Surface::List, Some("content-webview-2"))
            .is_none());
        assert!(popup
            .take(Surface::List, Some("content-webview-1"))
            .is_some());
        assert!(popup.take(Surface::List, None).is_none(), "already taken");
    }
}
