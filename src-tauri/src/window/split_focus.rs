use crate::isolate::PlatformAccess as _;
use crate::state::browser_state::BrowserState;
use tauri::{AppHandle, Manager};
/// Selects the split pane the person moved into. Callers report only focus that a click or a key
/// caused: the engine also focuses pages by itself, for example while restoring a session, and that
/// focus must not change the selected pane.
pub fn focus_pane(app: &AppHandle, tab_id: &str, label: &str, token: &str) {
    // Capture this guard before queuing: presentation events may finish after drop.
    // Pages report every click, so the common case (the pane is already selected) stays cheap.
    if super::tab_drag_preview::active(app)
        || app
            .state::<BrowserState>()
            .active_tab_ids()
            .contains(&tab_id.to_owned())
    {
        return;
    }
    let (app, id, label, token) = (
        app.clone(),
        tab_id.to_owned(),
        label.to_owned(),
        token.to_owned(),
    );
    tauri::async_runtime::spawn(async move {
        let state = app.state::<BrowserState>();
        let _operation = state.session().operation().await;
        if super::tab_drag_preview::active(&app)
            || !super::navigation_state::is_current_generation(&app, &label, &token)
            || state
                .surfaces()
                .is_overlay_open()
                .lock()
                .map(|v| *v)
                .unwrap_or(true)
            || state
                .surfaces()
                .workspace_switcher_open()
                .lock()
                .map(|v| *v)
                .unwrap_or(true)
            || state
                .surfaces()
                .bookmark_context_menu_open()
                .lock()
                .map(|v| *v)
                .unwrap_or(true)
            || !state
                .window_of_tab(&id)
                .ok()
                .and_then(|window| state.current_split_in(&window))
                .is_some_and(|layout| layout.contains(&id))
            || state.active_tab_ids().contains(&id)
        {
            return;
        }
        if state.select_tab_committed(&id).is_err() {
            crate::error_log::ignored(crate::security::emit_shell(
                &app,
                "browser-error",
                "Could not select the focused split pane",
            ));
            return;
        }
        if let Ok(window) = state.window_of_tab(&id) {
            crate::state::publish::publish_tabs(&app, &state, &window);
        }
    });
}
#[cfg(windows)]
pub fn install(
    app: &AppHandle,
    view: &tauri::Webview,
    tab_id: &str,
    token: &str,
) -> Result<(), String> {
    let (app, id, label, token) = (
        app.clone(),
        tab_id.to_owned(),
        view.label().to_owned(),
        token.to_owned(),
    );
    view.with_webview_isolated(move |platform| {
        let handler = webview2_com::FocusChangedEventHandler::create(crate::isolate::com::event(
            Box::new(move |_, _| {
                if pointer_pressed() {
                    focus_pane(&app, &id, &label, &token);
                }
                Ok(())
            }),
        ));
        let mut registration = 0;
        unsafe {
            crate::error_log::ignored(
                platform
                    .controller()
                    .add_GotFocus(&handler, &mut registration),
            );
        }
    })
    .map_err(|e| e.to_string())
}

/// A click gives the page focus while its button is still down. Focus that WebView2 gives a page
/// by itself, as when the panes of a restored session are created, comes with no button pressed.
#[cfg(windows)]
fn pointer_pressed() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    // VK_LBUTTON, VK_RBUTTON, VK_MBUTTON: the high bit is set while the button is down.
    [0x01, 0x02, 0x04]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(key) } < 0)
}

/// GTK counterpart: a pane becomes active when a click or a key moves keyboard focus to its WebView.
#[cfg(target_os = "linux")]
pub fn install(
    app: &AppHandle,
    view: &tauri::Webview,
    tab_id: &str,
    token: &str,
) -> Result<(), String> {
    let (app, id, label, token) = (
        app.clone(),
        tab_id.to_owned(),
        view.label().to_owned(),
        token.to_owned(),
    );
    view.with_webview_isolated(move |platform| {
        use gtk::prelude::WidgetExt;
        platform.inner().connect_focus_in_event(move |_, _| {
            // Focus moved by the toolkit itself, as while restoring a session, has no input event.
            let by_person = gtk::current_event().is_some_and(|event| {
                matches!(
                    event.event_type(),
                    gtk::gdk::EventType::ButtonPress
                        | gtk::gdk::EventType::KeyPress
                        | gtk::gdk::EventType::TouchBegin
                )
            });
            if by_person {
                focus_pane(&app, &id, &label, &token);
            }
            gtk::glib::Propagation::Proceed
        });
    })
    .map_err(|e| e.to_string())
}
