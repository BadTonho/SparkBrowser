use commands::account_containers::{
    create_account_container, create_container_tab, delete_account_container,
    get_account_containers, rename_account_container, set_tab_account_container,
};
use commands::app_lock::{
    app_lock_add_method, app_lock_disable, app_lock_enable, app_lock_remove_method,
    app_unlock_hello, app_unlock_password, app_unlock_vault_password, erase_locked_profile,
    get_lock_state, request_exit,
};
use commands::autofill::{get_autofill_settings, set_autofill_settings};
use commands::backup::{
    cancel_backup_unlock, choose_backup_file, choose_backup_sync_folder, commit_backup_import,
    create_local_backup, delete_local_backup, discard_backup_import, export_backup,
    finish_backup_preferences, get_backup_pending_preferences, get_backup_sync_state,
    get_local_backup_state, list_backup_sync_versions, preview_backup_import, pull_backup_sync,
    push_backup_sync, restore_local_backup, review_backup_sync_version, set_backup_encryption,
    set_backup_include_vault, set_backup_sync_config, set_backup_sync_options,
    set_local_backup_schedule, sync_backup_on_start, unlock_backup_file,
};
use commands::backup_github::{
    connect_github_backup, disconnect_github_backup, get_github_backup_state,
    list_github_backup_versions, push_github_backup, review_github_backup,
    review_github_backup_version, set_github_backup_auto,
};
use commands::backup_nextcloud::{
    nextcloud_login_cancel, nextcloud_login_poll, nextcloud_login_start,
};
use commands::bookmark_export::export_bookmarks;
use commands::browser_data::{clear_browser_data, estimate_cleanup};
use commands::capture_probe::full_page_capture_probe;
use commands::closed_tabs::{clear_closed_tabs, get_closed_tabs, reopen_closed_tab};
use commands::command_search::{get_saved_session, search_command_items};
use commands::dark_mode_probe::set_dark_mode_probe_scheme;
use commands::default_browser::{get_default_browser_status, set_default_browser};
use commands::error_report::{
    get_auto_error_report, get_recent_errors, get_unseen_errors, report_frontend_error,
    set_auto_error_report,
};
use commands::graphics::{get_graphics_status, restart_for_graphics, set_hardware_acceleration};
use commands::network::{get_network_status, restart_for_network, set_doh_provider};
use commands::new_tab::set_new_tab_preferences;
use commands::panels::prepare_panel;
use commands::private_session::{get_private_window_state, open_private_window};
use commands::profiles::{
    choose_profile, create_profile, delete_profile, get_launch_state, get_launcher_prefs,
    get_picker_state, list_profiles, open_profile, rename_profile, set_ask_profile_at_startup,
};
use commands::resources::{
    get_resource_usage, set_game_mode, set_performance_level, set_resource_limits,
    set_resource_monitor, set_tab_memory_levels,
};
use commands::search_suggestions::fetch_search_suggestions;
use commands::shutdown::{cancel_shutdown, confirm_shutdown, get_shutdown_state, prepare_shutdown};
use commands::site_icons::site_icons;
use commands::tab_dividers::{get_tab_dividers, set_tab_dividers};
use commands::tab_groups::{get_tab_groups, set_tab_groups};
use commands::vault::{
    vault_change_master_password, vault_copy_password, vault_copy_text, vault_create,
    vault_delete_entry, vault_dev_remove, vault_dev_seed, vault_export_csv, vault_hello_disable,
    vault_hello_enable, vault_import_csv, vault_list, vault_lock, vault_password_disable,
    vault_password_enable, vault_reset, vault_reveal, vault_rotate_key, vault_save_entry,
    vault_save_recovery_file, vault_set_auto_lock, vault_set_require_hello, vault_status,
    vault_unlock, vault_unlock_hello, vault_unlock_recovery,
};
use commands::vault_records::{
    vault_record_delete, vault_record_reveal, vault_record_save, vault_records_list,
};
use commands::vault_totp::{vault_scan_qr, vault_totp_code};
use commands::webview_runtime::{get_webview_runtime_status, restart_webview_runtime};
use commands::zoom::{apply_backup_zoom, get_site_zoom, set_site_zoom};
pub mod app_lock;
mod auto_report;
pub mod autofill;
pub mod backup;
pub mod brake;
pub mod commands;
pub mod database;
pub mod default_browser;
pub mod downloads;
pub mod error_log;
pub mod extensions;
pub mod feeds;
pub mod graphics;
pub mod hang_stack;
pub mod instance_link;
pub mod isolate;
pub mod launch_action;
pub mod legacy;
pub mod media;
mod native_tests;
pub mod network;
pub mod privacy;
pub mod private_session;
pub mod profile;
pub mod recovery;
pub mod resources;
pub mod search_engines;
pub mod security;
pub mod session_start;
pub mod shutdown;
pub mod site_permissions;
pub mod state;
pub mod sync;
pub mod system_usage;
pub mod taskbar;
pub mod updates;
pub mod vault;
pub mod video_download;
pub mod webview_runtime;
pub mod window;
pub mod zoom;
use commands::media::{
    enter_video_pip, exit_video_pip, get_tab_media, refresh_tab_media, set_pip_window_shadow,
    set_tab_muted, set_tab_volume,
};
use commands::minimum_font_probe::set_minimum_font_probe_size;
use commands::night_light::set_night_light;
use commands::now_playing::{control_now_playing, get_now_playing};
use commands::windows::{
    detach_tab_to_new_window, get_browser_windows, move_tab_to_window, open_browser_window,
    open_snap_layouts,
};

use commands::diagnostics::get_diagnostics;
use commands::discord_widget::{control_discord_widget, get_discord_widget};
use commands::downloads::{
    cancel_download, choose_download_location, clear_all_downloads, control_download,
    enqueue_download, get_download_location, get_download_security_level, get_download_tasks,
    get_download_visual, get_downloads, open_download, reset_download_location, reveal_download,
    set_download_checksum, set_download_security_level,
};
use commands::experiments::{
    get_experimental_flags, reset_experimental_flags, set_experimental_flag,
};
use commands::extensions::{
    get_extension_action, get_installed_extensions, install_extension_from_archive,
    install_extension_from_url, load_unpacked_extension, open_extension_options,
    open_extension_popup, remove_extension, toggle_extension,
};
use commands::feeds::{delete_feed, get_feed_entries, get_feeds, refresh_feed, save_feed};
use commands::navigation::{
    focus_address_bar, go_back, go_forward, navigate_to, reload_page, sync_viewport_bounds,
};
use commands::notes::{delete_page_note, get_page_note, save_page_note, search_page_notes};
use commands::overlays::{
    set_bookmark_context_menu_overlay, set_commands_popover, set_downloads_popover, set_error_card,
    set_history_overlay, set_history_tab, set_media_popover, set_overlay_visibility,
    set_permission_popover, set_privacy_popover, set_quick_settings_popover, set_resources_popover,
    set_settings_overlay, set_suggestions_popover, set_tools_popover, set_video_download_popover,
    set_workspace_switcher_overlay, set_zoom_popover,
};
use commands::persistence::{
    clear_browsing_history, create_bookmark_folder, delete_bookmark_folder, delete_history_entries,
    get_bookmark_data, get_history, remove_bookmark, rename_bookmark_folder, save_bookmark,
};
use commands::privacy::{
    get_filter_lists_status, get_gpc, get_privacy_stats, get_shield_exceptions,
    get_site_protection, get_tracking_cleaning, set_auto_skip_ads, set_forced_dark_mode, set_gpc,
    set_shield_exceptions, set_site_protection, set_tracking_cleaning, toggle_adblock_shield,
};
use commands::privacy_settings::{
    allow_http_once, get_privacy_settings, set_history_retention, set_https_only,
    set_popup_setting, set_smart_screen, set_taskbar_sites,
};
use commands::qr_code::save_qr_code_png;
use commands::reader::get_reader_article;
use commands::recovery::get_recovery_status;
use commands::saved_sessions::{
    delete_named_session, get_saved_sessions, rename_named_session, restore_named_session,
    save_named_session,
};
use commands::shortcuts::set_keyboard_shortcuts;
use commands::site_permissions::{
    get_site_permissions, respond_site_permission, set_site_permission,
};
use commands::site_search::{
    delete_site_search_shortcut, get_site_search_shortcuts, save_site_search_shortcut,
};
use commands::split_view::{
    commit_split_ratio, dock_tab_to_split, move_tab_in_split, set_split_view,
};
use commands::tab_organizer::close_tabs_reviewed;
use commands::tabs::{
    auto_hibernate_inactive_tabs, close_tab, create_ephemeral_tab, create_tab, get_tabs,
    get_tabs_memory, hibernate_inactive_tabs, hibernate_other_workspaces, hibernate_tab,
    move_tab_to_workspace, reorder_tabs, set_ask_download_destination, set_hibernation_exemptions,
    set_resident_limit, set_tab_pinned, switch_tab,
};
use commands::updates::{
    check_for_updates, download_update, get_update_state, install_update, set_auto_update,
    set_update_channel,
};
use commands::video_download::{download_video, scan_page_videos};
use commands::web_apps::toggle_web_app;
use commands::workspaces::{
    create_workspace, delete_workspace, get_active_workspace, get_workspace_isolation,
    get_workspaces, set_workspace_isolation, switch_workspace, update_workspace,
};
use database::connection::init_database;
use state::browser_state::BrowserState;
use tauri::{Manager, WindowEvent};
use window::tab_drag_preview::set_tab_drag_preview;
use window::tab_hover_card::{refresh_tab_previews, set_tab_hover_card};
use window::vibrancy::apply_native_vibrancy;
use window::webview_manager::BOOKMARK_CONTEXT_MENU_WEBVIEW_LABEL;

/// Ends a launch whose arguments cannot be used. It runs before the panic hook is installed, so a
/// panic here would close Spark without a trace: the refusal is written to the error log of the
/// application's data folder instead, and printed.
fn refuse_launch(config: &tauri::utils::config::Config, summary: &str, details: &str) {
    if let Some(data_directory) = graphics::data_directory(config) {
        error_log::rejected_launch(&data_directory, error_log::Level::Error, summary, details);
    }
    eprintln!("{summary}: {details}");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Built first so a launch refused below can still be written to the error log.
    let mut context = tauri::generate_context!();
    let mode = match private_session::Mode::from_args() {
        Ok(mode) => mode,
        Err(code) => {
            return refuse_launch(
                context.config(),
                "Spark did not start: the private window arguments are invalid",
                &code,
            )
        }
    };
    if let private_session::Mode::Cleanup(root) = &mode {
        crate::error_log::ignored(private_session::remove_session(root));
        return;
    }
    // A restarted Spark that cannot wait for the process it replaces still starts: the profile lock
    // below keeps the two from using the same profile at once.
    if let Err(code) = webview_runtime::restart::wait_for_parent() {
        if let Some(data_directory) = graphics::data_directory(context.config()) {
            error_log::rejected_launch(
                &data_directory,
                error_log::Level::Warning,
                "A restarted Spark could not wait for the process it replaces",
                &code,
            );
        }
    }
    updates::initialize_crypto();
    if let Err(error) = native_tests::configure(&mut context) {
        return refuse_launch(
            context.config(),
            "Spark did not start: the native test directory is invalid",
            &error.to_string(),
        );
    }
    // Every Spark process shares one taskbar identity, so their windows group under one icon.
    taskbar::identify_process(&context.config().identifier);
    let role = private_session::PrivateRole::from_mode(mode);
    // Private windows are not profiles: they ignore `--profile`.
    let mut profile_id = if role.is_private() {
        None
    } else {
        match profile::requested_id() {
            Ok(id) => id,
            Err(code) => {
                return refuse_launch(
                    context.config(),
                    "Spark did not start: the --profile argument is invalid",
                    &code,
                )
            }
        }
    };
    // Where the Default profile lives, read before any directory is redirected.
    let (Some(local_root), Some(default_data)) = (
        profile::local_root(context.config()),
        graphics::data_directory(context.config()),
    ) else {
        eprintln!("Spark startup failed: application data directory is unavailable");
        return;
    };
    // The helper that erases a profile after the process that asked has exited: no window, no profile.
    match app_lock::erase::requested() {
        Ok(Some(id)) => {
            if let Err(details) = app_lock::erase::run_helper(&local_root, &default_data, &id) {
                eprintln!("Spark could not erase the profile: {details}");
            }
            return;
        }
        Ok(None) => {}
        Err(code) => {
            return refuse_launch(
                context.config(),
                "Spark did not start: the --erase-profile argument is invalid",
                &code,
            )
        }
    }
    // A start that names no profile opens the one chosen last, or asks which one (the first time there
    // is a choice, and every time when the person wants that).
    let picker = !role.is_private()
        && !profile::profile_requested()
        && match profile::launcher::startup(&local_root) {
            profile::launcher::Startup::Picker => true,
            profile::launcher::Startup::Profile(id) => {
                profile_id = id;
                false
            }
        };
    if picker {
        profile::configure_launcher(&mut context, &local_root);
    } else {
        profile::configure(&mut context, profile_id.as_deref(), &local_root);
    }
    private_session::configure(&mut context, role.launch());
    // Move a profile created under the old name before any webview opens it.
    if !role.is_private() && profile_id.is_none() && !picker {
        legacy::migrate_profile(&context.config().identifier);
    }
    // Each profile has its own Windows Hello key, so two profiles never replace each other's.
    vault::hello::use_profile(profile_id.as_deref());
    let profile_role = profile::ProfileRole::new(profile_id.as_deref(), local_root, default_data)
        .with_picker(picker);
    // What this launch was asked to do. A private window ignores these arguments. An invalid one is
    // reported once the error log is available.
    let (requested, invalid_argument) = match role.is_private() {
        true => (None, None),
        false => match launch_action::parse(&std::env::args().collect::<Vec<_>>()) {
            Ok(action) => (action, None),
            Err(details) => (None, Some(details)),
        },
    };
    let Some(data_directory) = graphics::data_directory(context.config()) else {
        eprintln!("Spark startup failed: application data directory is unavailable");
        return;
    };
    let profile_lock = match recovery::profile_lock::ProfileLock::acquire(&data_directory) {
        Ok(lock) => lock,
        Err(error) => {
            if matches!(error, std::fs::TryLockError::WouldBlock) && !role.is_private() {
                // Spark is already running: it opens the window this launch was meant to show.
                let action = requested
                    .clone()
                    .unwrap_or(launch_action::LaunchAction::NewWindow);
                match instance_link::ask_running_instance(&data_directory, &action) {
                    Ok(true) => return,
                    Ok(false) => {}
                    Err(details) => error_log::rejected_launch(
                        &data_directory,
                        error_log::Level::Warning,
                        "Spark could not ask the running instance for a window",
                        &details,
                    ),
                }
            }
            let (level, message) = if matches!(error, std::fs::TryLockError::WouldBlock) {
                (
                    error_log::Level::Warning,
                    "Spark startup skipped: the profile is already in use",
                )
            } else {
                (
                    error_log::Level::Error,
                    "Spark startup failed: could not lock the profile",
                )
            };
            if !role.is_private() {
                error_log::rejected_launch(&data_directory, level, message, &error.to_string());
            }
            eprintln!("{message}: {error}");
            return;
        }
    };
    // Graphics flags are read once, when the first webview starts, so they are set here. Private
    // windows and restarted children keep whatever their parent put in the environment.
    if !role.is_private() {
        graphics::apply_environment(graphics::load(&data_directory));
        // The same goes for the DNS over HTTPS proxy: the engine takes its address when it starts.
        network::apply_environment(network::load(&data_directory));
        error_log::install(&data_directory);
    }
    if let Some(details) = invalid_argument {
        error_log::report(
            error_log::Level::Warning,
            "launch",
            "Spark ignored an invalid launch argument",
            &details,
        );
    }
    if requested == Some(launch_action::LaunchAction::NewPrivateWindow) && !picker {
        if let Some(local) = profile::local_root(context.config()) {
            match launch_action::open_private_alone(&data_directory, &local) {
                Ok(true) => return,
                Ok(false) => {}
                Err(details) => error_log::report(
                    error_log::Level::Warning,
                    "launch",
                    "Spark could not open a private window alone, so it is starting normally",
                    &details,
                ),
            }
        }
    }
    let pending_launches = launch_action::PendingLaunches::default();
    let mut requested_at_start = requested;
    let graphics_service = graphics::GraphicsService::new(graphics::running_accelerated());
    let builder = tauri::Builder::default();
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(security::linux_shell_navigation_guard());
    builder
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(
            window::new_tab::system_wallpaper::protocol::SCHEME,
            window::new_tab::system_wallpaper::protocol::handle,
        )
        .manage(role)
        .manage(profile_role)
        .manage(app_lock::AppLockService::default())
        .manage(profile_lock)
        .manage(graphics_service)
        .manage(pending_launches)
        .manage(taskbar::TaskbarService::default())
        .manage(BrowserState::default())
        .manage(autofill::AutofillService::default())
        .manage(autofill::popup::AutofillPopup::default())
        .manage(window::fullscreen::FullscreenState::default())
        .manage(webview_runtime::RuntimeService::default())
        .manage(window::new_tab::NewTabService::default())
        .manage(window::new_tab::system_wallpaper::SystemWallpaper::default())
        .manage(window::settings_tab::SettingsTabSessions::default())
        .manage(window::history_overlay::tab::HistoryTabSessions::default())
        .manage(window::new_tab::widgets::Widgets::default())
        .manage(window::tab_drag_preview::DragPreview::default())
        .manage(window::tab_hover_card::HoverCard::default())
        .manage(window::night_light::NightLight::default())
        .manage(webview_runtime::process_failure::ProcessFailures::default())
        .manage(backup::nextcloud::NextcloudLogin::default())
        .manage(backup::github_backup::GitHubBackupRuntime::default())
        .manage(zoom::ZoomService::default())
        .manage(media::MediaService::default())
        .manage(media::visualizer::Visualizer::default())
        .manage(window::media_popover::MediaPopover::default())
        .manage(window::tools_popover::ToolsPopover::default())
        .manage(window::downloads_popover::DownloadsPopover::default())
        .manage(window::suggestions_popover::SuggestionsPopover::default())
        .manage(window::commands_popover::CommandsPopover::default())
        .manage(window::resources_popover::ResourcesPopover::default())
        .manage(window::video_download_popover::VideoDownloadPopover::default())
        .manage(resources::Resources::default())
        .manage(vault::service::VaultService::default())
        .manage(vault::clipboard::VaultClipboard::default())
        .manage(window::quick_settings_popover::QuickSettingsPopover::default())
        .manage(window::settings_overlay::SettingsOverlay::default())
        .manage(window::privacy_popover::PrivacyPopover::default())
        .manage(window::permission_popover::PermissionPopover::default())
        .manage(window::error_card::ErrorCard::default())
        .manage(window::history_overlay::HistoryOverlay::default())
        .manage(window::zoom_popover::ZoomPopover::default())
        .manage(shutdown::ShutdownService::default())
        .manage(backup::service::BackupService::default())
        .manage(site_permissions::PermissionRequests::default())
        .manage(downloads::manager::DownloadManager::default())
        .manage(downloads::location::DownloadLocation::default())
        .manage(downloads::security::Policy::default())
        .on_page_load(|webview, payload| {
            crate::isolate::run(|| {
                webview_runtime::interface_watch::page_load(webview.label(), payload.event());
            });
        })
        .on_window_event(|window, event| {
            crate::isolate::run(|| {
                window::night_light::on_window_event(window, event);
                if matches!(event, WindowEvent::Destroyed) {
                    webview_runtime::interface_watch::forget(window.label());
                }
                if matches!(
                    event,
                    WindowEvent::Moved(_)
                        | WindowEvent::Resized(_)
                        | WindowEvent::ScaleFactorChanged { .. }
                ) {
                    window::browser_windows::capture_geometry(window);
                }
                if state::tab_model::is_window_label(window.label())
                    && matches!(event, WindowEvent::Resized(_))
                    && window::fullscreen::any_active(window.app_handle())
                {
                    let app = window.app_handle();
                    if let Some(state) = app.try_state::<BrowserState>() {
                        crate::error_log::ignored(window::viewport::sync_content_geometry(
                            app, &state,
                        ));
                    }
                }
                if window.label() != "main"
                    && crate::state::tab_model::is_window_label(window.label())
                {
                    // Another browser window: its tabs move to the recently closed list.
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let (app, id) = (window.app_handle().clone(), window.label().to_string());
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) = window::browser_windows::closed(&app, &id).await {
                                crate::error_log::ignored(crate::security::emit_shell(
                                    &app,
                                    "browser-error",
                                    error,
                                ));
                            }
                        });
                        return;
                    }
                }
                if window.label() == "main" {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        // A locked profile has nothing to save either, and the interface that would ask the
                        // usual questions is not there: closing ends the process.
                        if app_lock::is_locked(window.app_handle()) {
                            api.prevent_close();
                            app_lock::exit_locked(window.app_handle());
                            return;
                        }
                        // The profile picker has nothing to save: closing it just ends the process.
                        if window
                            .try_state::<profile::ProfileRole>()
                            .is_some_and(|role| role.is_picker())
                        {
                            return;
                        }
                        api.prevent_close();
                        if let Some(service) = window.try_state::<shutdown::ShutdownService>() {
                            crate::error_log::ignored(service.request(window.app_handle(), None));
                        }
                        return;
                    }
                }
                if state::tab_model::is_window_label(window.label())
                    && matches!(event, WindowEvent::Focused(false))
                {
                    window::zoom_popover::focus_lost(window.app_handle());
                    window::tools_popover::focus_lost(window.app_handle());
                    window::downloads_popover::focus_lost(window.app_handle());
                    window::suggestions_popover::focus_lost(window.app_handle());
                    window::commands_popover::focus_lost(window.app_handle());
                    window::resources_popover::focus_lost(window.app_handle());
                    window::video_download_popover::focus_lost(window.app_handle());
                    window::quick_settings_popover::focus_lost(window.app_handle());
                    if let Some(state) = window.try_state::<BrowserState>() {
                        state
                            .surfaces()
                            .workspace_alt_pressed()
                            .store(false, std::sync::atomic::Ordering::SeqCst);
                        if let Ok(mut token) = state.surfaces().bookmark_context_menu_token().lock()
                        {
                            *token = None;
                        }
                        if let Ok(mut actions) =
                            state.surfaces().bookmark_context_menu_actions().lock()
                        {
                            actions.clear();
                        }
                        if let Ok(mut open) = state.surfaces().bookmark_context_menu_open().lock() {
                            *open = false;
                        }
                        if let Some(webview) = window
                            .app_handle()
                            .get_webview(BOOKMARK_CONTEXT_MENU_WEBVIEW_LABEL)
                        {
                            crate::error_log::ignored(webview.hide());
                        }
                    }
                    crate::error_log::ignored(crate::security::emit_shell_to(
                        window.app_handle(),
                        window.label(),
                        "workspace-shortcut-cancel",
                        (),
                    ));
                }
            });
        })
        .setup(move |app| {
            network::start();
            #[cfg(any(windows, target_os = "linux"))]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            if let Some(main_webview_window) = app.get_webview_window("main") {
                apply_native_vibrancy(&main_webview_window);
                #[cfg(target_os = "linux")]
                window::linux_layout::setup(&main_webview_window).map_err(std::io::Error::other)?;
            }

            if let Some(view) = app.get_webview("main") {
                security::harden(app.handle(), &view, true).map_err(std::io::Error::other)?;
                webview_runtime::initialize(app.handle(), &view).map_err(std::io::Error::other)?;
            }
            let state = app.state::<BrowserState>();
            error_log::watch(app.handle());
            webview_runtime::interface_watch::start(app.handle());
            if app.state::<profile::ProfileRole>().is_picker() {
                // Keep any URL/action passed at launch so choosing a profile forwards it.
                launch_action::keep_if_requested(app.handle(), requested_at_start.take());
                // The profile picker is only a window with a list: no database, tabs or page content.
                return Ok(());
            }

            let data_directory = app.path().app_data_dir()?;
            window::ephemeral::purge_all_ephemeral_data(app.handle())
                .map_err(std::io::Error::other)?;
            if app.state::<private_session::PrivateRole>().is_private() {
                if let Some(window) = app.get_webview_window("main") {
                    window
                        .set_title("Spark (Private)")
                        .map_err(std::io::Error::other)?;
                }
                private_session::seed_profile(app.handle()).map_err(std::io::Error::other)?;
            } else {
                private_session::purge_stale_sessions(app.handle())
                    .map_err(std::io::Error::other)?;
                commands::profiles::refresh_title(app.handle());
            }
            let filter_cache = data_directory.join("filter-lists").join("last-valid.json");
            let prepare_filters = std::thread::Builder::new()
                .name("spark-filter-startup".into())
                .spawn(move || {
                    let started = std::time::Instant::now();
                    let lists = privacy::filter_lists::FilterLists::new(filter_cache);
                    (lists, started.elapsed())
                })?;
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
            if app_lock::ops::is_enabled(&conn).map_err(std::io::Error::other)? {
                app.state::<app_lock::AppLockService>().set_locked(true);
            }
            app.state::<autofill::AutofillService>()
                .apply(autofill::load_settings(&conn).map_err(std::io::Error::other)?);
            app.state::<downloads::location::DownloadLocation>()
                .load(&conn)
                .map_err(std::io::Error::other)?;
            app.state::<downloads::security::Policy>().load(&conn);
            // Secrets saved under the pre-rename names follow the profile; a locked keyring just retries next start.
            crate::error_log::ignored(backup::migrate_legacy_secrets(
                &conn,
                &app.state::<backup::service::BackupService>()
                    .sync
                    .credentials,
            ));
            let legacy_credential = database::preferences_repo::load(
                &conn,
                database::preferences_repo::BACKUP_SYNC_SECRET_KEY,
            )
            .map_err(std::io::Error::other)?
            .is_some();
            if legacy_credential
                && backup::sync::resolve_secret(
                    &conn,
                    &app.state::<backup::service::BackupService>().sync,
                )
                .is_err()
            {
                let service = app.state::<backup::service::BackupService>();
                *service
                    .sync
                    .last_error
                    .lock()
                    .map_err(|_| std::io::Error::other("Sync state unavailable"))? =
                    Some("backup.sync_secure_storage_failed".into());
            }
            if let Some(settings) = database::preferences_repo::load(
                &conn,
                database::preferences_repo::TRACKING_CLEANING_KEY,
            )
            .ok()
            .flatten()
            .and_then(|value| {
                serde_json::from_str::<privacy::tracking_parameters::TrackingSettings>(&value).ok()
            })
            .and_then(|settings| settings.validate().ok())
            {
                state
                    .policies()
                    .set_tracking_settings(settings)
                    .map_err(|_| std::io::Error::other("Tracking settings unavailable"))?;
            }
            if let Some(settings) =
                database::preferences_repo::load(&conn, database::preferences_repo::GPC_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| {
                        serde_json::from_str::<privacy::tracking_parameters::TrackingSettings>(
                            &value,
                        )
                        .ok()
                    })
                    .and_then(|settings| settings.validate().ok())
            {
                state
                    .policies()
                    .set_gpc_settings(settings)
                    .map_err(|_| std::io::Error::other("GPC settings unavailable"))?;
            }
            if let Some(settings) = database::preferences_repo::load(
                &conn,
                database::preferences_repo::SHIELD_EXCEPTIONS_KEY,
            )
            .ok()
            .flatten()
            .and_then(|value| {
                serde_json::from_str::<privacy::tracking_parameters::TrackingSettings>(&value).ok()
            })
            .and_then(|settings| settings.validate().ok())
            {
                state
                    .policies()
                    .set_shield_settings(settings)
                    .map_err(|_| std::io::Error::other("Shield settings unavailable"))?;
            }
            if let Some(site_protections) = database::preferences_repo::load(
                &conn,
                database::preferences_repo::SITE_PROTECTIONS_KEY,
            )
            .ok()
            .flatten()
            .and_then(|value| {
                serde_json::from_str::<privacy::site_protections::SiteProtections>(&value).ok()
            }) {
                state
                    .policies()
                    .set_site_protections(site_protections)
                    .map_err(|_| std::io::Error::other("Site protections unavailable"))?;
            }
            state.policies().set_workspace_isolation(
                database::preferences_repo::load_bool(
                    &conn,
                    database::preferences_repo::WORKSPACE_ISOLATION_KEY,
                )
                .unwrap_or(false),
            );
            let history_retention =
                crate::database::history_repo::HistoryRetention::from_preference(
                    crate::database::preferences_repo::load(
                        &conn,
                        crate::database::preferences_repo::HISTORY_RETENTION_KEY,
                    )
                    .ok()
                    .flatten(),
                );
            state
                .policies()
                .set_history_retention_months(history_retention.state_value());
            auto_report::start(
                app.handle(),
                database::preferences_repo::load_bool(
                    &conn,
                    database::preferences_repo::AUTO_ERROR_REPORT_KEY,
                )
                .unwrap_or(false),
            );
            app.state::<taskbar::TaskbarService>().set_sites_enabled(
                crate::database::preferences_repo::load(
                    &conn,
                    crate::database::preferences_repo::TASKBAR_SITES_KEY,
                )
                .ok()
                .flatten()
                .as_deref()
                    != Some("false"),
            );
            state.policies().set_allow_popups(
                crate::database::preferences_repo::load_bool(
                    &conn,
                    crate::database::preferences_repo::ALLOW_POPUPS_KEY,
                )
                .unwrap_or(false),
            );
            state.policies().https_only().set_enabled(
                crate::database::preferences_repo::load_bool(
                    &conn,
                    crate::database::preferences_repo::HTTPS_ONLY_KEY,
                )
                .unwrap_or(false),
            );
            state.policies().set_smart_screen_enabled(
                crate::database::preferences_repo::load(
                    &conn,
                    crate::database::preferences_repo::SMART_SCREEN_KEY,
                )
                .ok()
                .flatten()
                .as_deref()
                    != Some("false"),
            );
            crate::database::history_repo::prune_expired(
                &conn,
                history_retention,
                crate::database::history_repo::current_unix_timestamp(),
            )
            .map_err(std::io::Error::other)?;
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
            profile_startup.finish(true, 0);
            drop(profile_startup);
            // Prepare the database and the filter engine in parallel. The first
            // content view still starts with the complete blocking rules.
            error_log::trail("start-up: waiting for the filter lists");
            let (lists, filter_duration) = prepare_filters
                .join()
                .map_err(|_| std::io::Error::other("Filter-list initialization failed"))?;
            state.infrastructure().diagnostics().record(
                "startup.filters",
                filter_duration,
                0,
                true,
            );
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
            if let Some(action) = requested_at_start
                .take()
                .filter(|action| *action != launch_action::LaunchAction::NewWindow)
            {
                launch_action::keep_for_later(app.handle(), action);
            }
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
            // The password vault locks itself once it has been idle for the time chosen in Settings,
            // and when the computer's session is locked (looked at only while the vault is open).
            let vault_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(vault::system_lock::CHECK_EVERY).await;
                    let service = vault_handle.state::<vault::service::VaultService>();
                    let now = std::time::Instant::now();
                    let locked = if service.lock_if_idle(now) {
                        true
                    } else if service.is_unlocked(now)
                        && vault::system_lock::session_is_locked().await
                        && service.lock()
                    {
                        error_log::report(
                            error_log::Level::Info,
                            "vault",
                            "the vault was locked because the computer was locked",
                            "",
                        );
                        true
                    } else {
                        false
                    };
                    if locked {
                        if let Some(autofill) =
                            vault_handle.try_state::<autofill::AutofillService>()
                        {
                            autofill.clear_all();
                        }
                        error_log::ignored(security::emit_shell(&vault_handle, "vault-locked", ()));
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(commands::access::shell_only(tauri::generate_handler![
            get_feeds,
            get_experimental_flags,
            set_experimental_flag,
            reset_experimental_flags,
            get_feed_entries,
            save_feed,
            delete_feed,
            refresh_feed,
            get_tracking_cleaning,
            set_tracking_cleaning,
            get_gpc,
            set_gpc,
            get_shield_exceptions,
            set_shield_exceptions,
            get_site_protection,
            set_site_protection,
            get_filter_lists_status,
            get_account_containers,
            create_account_container,
            rename_account_container,
            delete_account_container,
            set_tab_account_container,
            create_container_tab,
            full_page_capture_probe,
            set_dark_mode_probe_scheme,
            set_minimum_font_probe_size,
            get_webview_runtime_status,
            restart_webview_runtime,
            focus_address_bar,
            set_new_tab_preferences,
            refresh_tab_media,
            set_tab_volume,
            enter_video_pip,
            set_pip_window_shadow,
            set_night_light,
            open_browser_window,
            move_tab_to_window,
            detach_tab_to_new_window,
            open_snap_layouts,
            get_browser_windows,
            exit_video_pip,
            get_tab_media,
            get_now_playing,
            get_discord_widget,
            control_discord_widget,
            control_now_playing,
            set_tab_muted,
            search_command_items,
            fetch_search_suggestions,
            get_saved_session,
            get_site_zoom,
            set_site_zoom,
            apply_backup_zoom,
            get_shutdown_state,
            prepare_shutdown,
            confirm_shutdown,
            cancel_shutdown,
            control_download,
            set_download_checksum,
            get_recovery_status,
            get_closed_tabs,
            get_tab_dividers,
            set_tab_dividers,
            get_tab_groups,
            set_tab_groups,
            reopen_closed_tab,
            clear_closed_tabs,
            export_backup,
            prepare_panel,
            site_icons,
            get_graphics_status,
            set_hardware_acceleration,
            restart_for_graphics,
            get_network_status,
            set_doh_provider,
            restart_for_network,
            export_bookmarks,
            choose_backup_file,
            discard_backup_import,
            preview_backup_import,
            commit_backup_import,
            get_backup_pending_preferences,
            finish_backup_preferences,
            get_backup_sync_state,
            choose_backup_sync_folder,
            set_backup_sync_config,
            nextcloud_login_start,
            nextcloud_login_poll,
            nextcloud_login_cancel,
            get_github_backup_state,
            connect_github_backup,
            set_github_backup_auto,
            disconnect_github_backup,
            push_github_backup,
            review_github_backup,
            list_github_backup_versions,
            review_github_backup_version,
            set_backup_sync_options,
            sync_backup_on_start,
            list_backup_sync_versions,
            review_backup_sync_version,
            push_backup_sync,
            pull_backup_sync,
            unlock_backup_file,
            cancel_backup_unlock,
            get_local_backup_state,
            set_local_backup_schedule,
            set_backup_encryption,
            set_backup_include_vault,
            create_local_backup,
            delete_local_backup,
            restore_local_backup,
            get_update_state,
            set_update_channel,
            check_for_updates,
            set_auto_update,
            download_update,
            install_update,
            get_saved_sessions,
            save_named_session,
            rename_named_session,
            delete_named_session,
            restore_named_session,
            get_site_search_shortcuts,
            save_site_search_shortcut,
            delete_site_search_shortcut,
            get_page_note,
            search_page_notes,
            save_page_note,
            delete_page_note,
            vault_status,
            vault_create,
            vault_unlock,
            vault_unlock_recovery,
            vault_unlock_hello,
            vault_hello_enable,
            vault_hello_disable,
            vault_password_enable,
            vault_password_disable,
            vault_rotate_key,
            vault_set_require_hello,
            vault_import_csv,
            vault_export_csv,
            vault_save_recovery_file,
            vault_dev_seed,
            vault_dev_remove,
            vault_lock,
            vault_list,
            vault_reveal,
            vault_save_entry,
            vault_delete_entry,
            vault_records_list,
            get_autofill_settings,
            set_autofill_settings,
            vault_record_reveal,
            vault_record_save,
            vault_record_delete,
            vault_change_master_password,
            vault_set_auto_lock,
            vault_reset,
            vault_copy_password,
            vault_copy_text,
            vault_totp_code,
            vault_scan_qr,
            list_profiles,
            create_profile,
            rename_profile,
            delete_profile,
            open_profile,
            get_launch_state,
            get_picker_state,
            choose_profile,
            get_launcher_prefs,
            set_ask_profile_at_startup,
            get_lock_state,
            app_unlock_password,
            app_unlock_vault_password,
            app_unlock_hello,
            request_exit,
            erase_locked_profile,
            app_lock_enable,
            app_lock_add_method,
            app_lock_remove_method,
            app_lock_disable,
            close_tabs_reviewed,
            set_split_view,
            dock_tab_to_split,
            move_tab_in_split,
            set_tab_drag_preview,
            set_tab_hover_card,
            refresh_tab_previews,
            commit_split_ratio,
            get_site_permissions,
            set_site_permission,
            respond_site_permission,
            get_diagnostics,
            navigate_to,
            go_back,
            go_forward,
            reload_page,
            sync_viewport_bounds,
            get_tabs,
            get_tabs_memory,
            set_resident_limit,
            set_hibernation_exemptions,
            set_ask_download_destination,
            set_tab_pinned,
            create_tab,
            create_ephemeral_tab,
            open_private_window,
            get_private_window_state,
            get_reader_article,
            switch_tab,
            close_tab,
            hibernate_tab,
            hibernate_inactive_tabs,
            auto_hibernate_inactive_tabs,
            hibernate_other_workspaces,
            set_overlay_visibility,
            set_media_popover,
            set_zoom_popover,
            set_workspace_switcher_overlay,
            set_bookmark_context_menu_overlay,
            set_keyboard_shortcuts,
            get_history,
            clear_browsing_history,
            delete_history_entries,
            get_privacy_settings,
            set_history_retention,
            set_popup_setting,
            set_https_only,
            allow_http_once,
            set_smart_screen,
            set_taskbar_sites,
            get_bookmark_data,
            save_bookmark,
            remove_bookmark,
            create_bookmark_folder,
            rename_bookmark_folder,
            delete_bookmark_folder,
            get_privacy_stats,
            toggle_adblock_shield,
            set_auto_skip_ads,
            set_forced_dark_mode,
            set_tools_popover,
            set_downloads_popover,
            set_suggestions_popover,
            set_commands_popover,
            set_resources_popover,
            set_video_download_popover,
            clear_browser_data,
            estimate_cleanup,
            set_resource_limits,
            set_resource_monitor,
            get_resource_usage,
            set_tab_memory_levels,
            set_game_mode,
            set_performance_level,
            set_quick_settings_popover,
            set_settings_overlay,
            set_privacy_popover,
            set_permission_popover,
            set_error_card,
            set_history_overlay,
            set_history_tab,
            get_workspaces,
            get_active_workspace,
            switch_workspace,
            get_workspace_isolation,
            set_workspace_isolation,
            create_workspace,
            update_workspace,
            delete_workspace,
            reorder_tabs,
            move_tab_to_workspace,
            get_downloads,
            get_download_location,
            get_download_security_level,
            set_download_security_level,
            choose_download_location,
            reset_download_location,
            get_download_tasks,
            get_download_visual,
            open_download,
            reveal_download,
            cancel_download,
            enqueue_download,
            scan_page_videos,
            download_video,
            clear_all_downloads,
            get_installed_extensions,
            load_unpacked_extension,
            toggle_extension,
            remove_extension,
            get_extension_action,
            install_extension_from_url,
            install_extension_from_archive,
            open_extension_popup,
            open_extension_options,
            save_qr_code_png,
            toggle_web_app,
            report_frontend_error,
            get_recent_errors,
            get_unseen_errors,
            get_auto_error_report,
            set_auto_error_report,
            get_default_browser_status,
            set_default_browser
        ]))
        .build(context)
        .expect("error while building Spark")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => {
                api.prevent_exit();
                if app_lock::is_locked(app) {
                    app_lock::exit_locked(app);
                    return;
                }
                crate::error_log::ignored(
                    app.state::<shutdown::ShutdownService>().request(app, None),
                );
            }
            tauri::RunEvent::Exit => {
                vault::clipboard::clear_on_exit(app);
                error_log::clean_exit()
            }
            _ => {}
        });
}
