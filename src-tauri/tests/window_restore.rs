#![cfg(windows)]

use rusqlite::Connection;
use spark_browser_lib::{
    database::{
        connection::initialize_schema,
        session_repo,
        session_windows_repo::{self, WindowRecord},
    },
    recovery::startup,
    state::{browser_state::BrowserState, tab_model::TabInfo},
    window::browser_windows::{apply_geometry, capture_all},
};
use tauri::{test, window::WindowBuilder, Manager, PhysicalPosition};

/// Exercise real monitor selection without loading any webviews or opening a user profile.
#[test]
#[ignore = "opens native windows and requires two extended displays"]
fn maximized_windows_reopen_on_separate_displays() {
    // A second connection observes the same in-memory database after Spark saves.
    let uri = "file:window-restore-test?mode=memory&cache=shared";
    let db = Connection::open(uri).unwrap();
    initialize_schema(&db).unwrap();
    let mut tabs = [
        TabInfo::new_default("tab-1".into(), "https://example.test/".into(), true),
        TabInfo::new_default("tab-2".into(), "https://example.test/".into(), true),
    ];
    tabs[1].window_id = "window-2".into();
    session_repo::save_session_tabs(&db, &tabs).unwrap();
    let windows = ["main", "window-2"].map(|id| WindowRecord {
        id: id.into(),
        ..Default::default()
    });
    session_windows_repo::save_session_windows(&db, &windows).unwrap();
    let state = BrowserState::default();
    startup::restore(&state, Connection::open(uri).unwrap()).unwrap();
    let app = tauri::Builder::<tauri::Wry>::default()
        .any_thread()
        .manage(state)
        .build(test::mock_context(test::noop_assets()))
        .unwrap();
    let open = |id| {
        WindowBuilder::new(&app, id)
            .title("Spark monitor restore test")
            .decorations(false)
            .inner_size(800.0, 600.0)
            .focused(false)
            .build()
            .unwrap()
    };
    let main = open("main");
    let second = open("window-2");
    let primary = main.primary_monitor().unwrap().unwrap();
    let monitors = main.available_monitors().unwrap();
    let other = monitors
        .iter()
        .find(|m| m.position() != primary.position())
        .expect("second display");
    let position = |monitor: &tauri::Monitor| {
        let origin = monitor.work_area().position;
        PhysicalPosition::new(origin.x + 40, origin.y + 40)
    };
    for window in [&main, &second] {
        window.set_position(position(&primary)).unwrap();
    }
    capture_all(app.handle());
    // Only sample the final maximized state, as when moving an already maximized
    // window. The last normal bounds still point at the primary display.
    second.set_position(position(other)).unwrap();
    main.maximize().unwrap();
    second.maximize().unwrap();
    capture_all(app.handle());
    app.state::<BrowserState>().persist_session().unwrap();
    let saved = session_windows_repo::load_session_windows(&db).unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!((saved[0].x, saved[0].y), (saved[1].x, saved[1].y));
    main.destroy().unwrap();
    second.destroy().unwrap();
    let main = open("restored-main");
    let second = open("restored-second");
    for ((window, target), record) in [(&main, &primary), (&second, other)]
        .into_iter()
        .zip(&saved)
    {
        assert_eq!(record.monitor.as_ref(), target.name());
        assert!(record.maximized);
        window.set_position(position(&primary)).unwrap();
        apply_geometry(window, record);
        assert!(window.is_maximized().unwrap());
        assert_eq!(
            window.current_monitor().unwrap().unwrap().position(),
            target.position()
        );
    }
    second.destroy().unwrap();
    main.destroy().unwrap();
}
