//! What Spark does once Tauri has built the application, before the first command arrives: the
//! shell window, the profile database and its saved settings, the last session, the filter lists
//! and the services that run in the background. Each phase writes to the error log's trail, so a
//! start-up that freezes says where it stopped.
mod settings;
mod vault_lock;

use crate::database::connection::init_database;
use crate::state::browser_state::BrowserState;
use crate::{
    app_lock, commands, database, downloads, error_log, extensions, instance_link, launch_action,
    media, network, privacy, private_session, profile, recovery, security, session_start, taskbar,
    updates, webview_runtime, window, zoom,
};
use std::error::Error;
use tauri::{App, Manager};

/// The `setup` hook of the Tauri builder. `requested_at_start` is what the launch asked for (an
/// address, a new private window...), which waits for the pages or for a profile to be chosen.
pub fn setup(
    app: &mut App,
    requested_at_start: Option<launch_action::LaunchAction>,
) -> Result<(), Box<dyn Error>> {
    network::start();
    prepare_shell(app)?;
    if app.state::<profile::ProfileRole>().is_picker() {
        // Keep any URL/action passed at launch so choosing a profile forwards it.
        launch_action::keep_if_requested(app.handle(), requested_at_start);
        // The profile picker is only a window with a list: no database, tabs or page content.
        return Ok(());
    }

    let state = app.state::<BrowserState>();
    let data_directory = app.path().app_data_dir()?;
    crate::privacy::shield_rules::init(&data_directory.join("filter-lists"));
    crate::privacy::shield_rules::start_updates();
    let filter_cache = data_directory.join("filter-lists").join("last-valid.json");
    let prepare_filters = std::thread::Builder::new()
        .name("spark-filter-startup".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            let lists = privacy::filter_lists::FilterLists::new(filter_cache);
            (lists, started.elapsed())
        })?;
    crate::resources::webkit_memory::apply_to_app(
        app.handle(),
        crate::resources::engine_flags::load(&data_directory),
    );
    crate::tools::ffmpeg::init(&data_directory);
    crate::tools::ffmpeg::install::update_later();
    crate::tools::lumen::init(&data_directory);
    crate::tools::lumen::install::update_in_background(app.handle().clone());
    prepare_profile_session(app)?;
    error_log::trail("start-up: opening the profile database and its preferences");
    let mut profile_startup = state.infrastructure().diagnostics().span("startup.profile");
    let conn = init_database(app.handle()).map_err(std::io::Error::other)?;
    database::preferences_repo::initialize_preferences_table(&conn)
        .map_err(std::io::Error::other)?;
    state.load_protection_preferences(&conn);
    extensions::updates::start(app.handle().clone());
    // Restored tabs may show extension pages; their guard needs the list before they load.
    if let Err(error) = extensions::pages::load(&conn) {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "extensions",
            "The installed extensions could not be read at start-up",
            &error,
        );
    }
    extensions::clean_storage(app.handle(), &conn);
    if app_lock::ops::is_enabled(&conn).map_err(std::io::Error::other)? {
        app.state::<app_lock::AppLockService>().set_locked(true);
    }
    settings::apply(app.handle(), &conn)?;
    // A background-downloaded update installs here, before the session is restored, so the
    // restart it causes leaves the previous run's clean-exit marker untouched.
    error_log::trail("start-up: installing a downloaded update, if there is one");
    updates::install_staged_at_startup(app.handle(), &conn);
    error_log::trail("start-up: restoring the last session");
    let recovery_status =
        recovery::startup::restore(&state, conn).map_err(std::io::Error::other)?;
    app.manage(recovery::RecoveryService::new(recovery_status));
    // The schema is migrated by now, so reads may get connections of their own.
    state
        .infrastructure()
        .open_read_pool(database::connection::database_path(&data_directory));
    start_services(app)?;
    profile_startup.finish(true, 0);
    drop(profile_startup);
    // Prepare the database and the filter engine in parallel. The first
    // content view still starts with the complete blocking rules.
    error_log::trail("start-up: waiting for the filter lists");
    let (lists, filter_duration) = prepare_filters
        .join()
        .map_err(|_| std::io::Error::other("Filter-list initialization failed"))?;
    state
        .infrastructure()
        .diagnostics()
        .record("startup.filters", filter_duration, 0, true);
    let lists = std::sync::Arc::new(lists);
    app.manage(lists.clone());
    #[cfg(target_os = "linux")]
    {
        let handle = app.handle().clone();
        lists.set_on_update(move || privacy::content_filter_linux::refresh(&handle));
        privacy::content_filter_linux::refresh(app.handle());
    }
    taskbar::start(app.handle());
    // A new window is what starting Spark already does; the rest waits for the pages.
    launch_action::keep_if_requested(app.handle(), requested_at_start);
    if app.state::<app_lock::AppLockService>().is_locked() {
        // A profile with an app lock shows nothing of itself until it is unlocked: no tab, page
        // or window. Unlocking runs the same last step.
        error_log::trail("start-up: the profile is locked, waiting for the secret");
        error_log::report(
            error_log::Level::Info,
            "app-lock",
            "the profile is locked: waiting for the secret before showing anything",
            "",
        );
    } else {
        session_start::start(app.handle())?;
    }
    // A second launch of Spark asks this process for a new window instead of failing.
    if !app.state::<private_session::PrivateRole>().is_private() {
        if let Err(error) = instance_link::serve(app.handle(), &data_directory) {
            error_log::report(
                error_log::Level::Warning,
                "instance-link",
                "Spark will not open a window when launched a second time",
                &error,
            );
        }
    }
    vault_lock::watch(app.handle().clone());
    Ok(())
}

/// The updater, the shell window's glass effect and layout, its guards and the watches on the
/// interface: what the profile picker needs as much as a browser window.
fn prepare_shell(app: &App) -> Result<(), Box<dyn Error>> {
    #[cfg(any(windows, target_os = "linux"))]
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())?;
    if let Some(main_webview_window) = app.get_webview_window("main") {
        window::vibrancy::apply_native_vibrancy(&main_webview_window);
        #[cfg(target_os = "linux")]
        window::linux_layout::setup(&main_webview_window).map_err(std::io::Error::other)?;
    }

    if let Some(view) = app.get_webview("main") {
        security::harden(app.handle(), &view, true).map_err(std::io::Error::other)?;
        webview_runtime::initialize(app.handle(), &view).map_err(std::io::Error::other)?;
    }
    error_log::watch(app.handle());
    webview_runtime::interface_watch::start(app.handle());
    Ok(())
}

/// Clears what temporary tabs left behind, and either fills a private session's profile or removes
/// private sessions that ended without cleaning up.
fn prepare_profile_session(app: &App) -> Result<(), Box<dyn Error>> {
    window::ephemeral::purge_all_ephemeral_data(app.handle()).map_err(std::io::Error::other)?;
    if app.state::<private_session::PrivateRole>().is_private() {
        if let Some(window) = app.get_webview_window("main") {
            window
                .set_title("Spark (Private)")
                .map_err(std::io::Error::other)?;
        }
        private_session::seed_profile(app.handle()).map_err(std::io::Error::other)?;
    } else {
        private_session::purge_stale_sessions(app.handle()).map_err(std::io::Error::other)?;
        commands::profiles::refresh_title(app.handle());
    }
    Ok(())
}

/// The services that need the restored session: downloads, the history writer, updates, zoom, the
/// new tab widgets and the audio visualizer.
fn start_services(app: &App) -> Result<(), Box<dyn Error>> {
    error_log::trail("start-up: starting downloads, history, updates and zoom");
    app.state::<downloads::manager::DownloadManager>()
        .initialize(app.handle())
        .map_err(std::io::Error::other)?;

    app.manage(database::navigation_writer::NavigationWriter::start(
        app.handle().clone(),
    )?);
    app.manage(updates::UpdateService::new(app.handle()).map_err(std::io::Error::other)?);
    app.state::<zoom::ZoomService>()
        .initialize(app.handle())
        .map_err(std::io::Error::other)?;
    window::new_tab::widgets::initialize(app.handle());
    media::visualizer::start(app.handle());
    Ok(())
}
