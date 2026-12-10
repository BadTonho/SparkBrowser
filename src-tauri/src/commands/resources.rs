//! Commands of the resources panel: limits and live numbers. Memory is limited by the interface (it
//! hibernates tabs); the processor and the network are limited here.
use crate::resources::{self, Limits, Usage};
use tauri::AppHandle;

/// `cpu_percent` and `network_kbps` are `0` for "no limit".
#[tauri::command]
pub fn set_resource_limits(app: AppHandle, limits: Limits) -> Result<(), String> {
    resources::configure(&app, limits).inspect_err(|error| {
        crate::error_log::warn(&format!("Could not apply the resource limits: {error}"));
    })
}

/// Measuring the network costs a little, so it runs only while the panel is open.
#[tauri::command]
pub fn set_resource_monitor(app: AppHandle, on: bool) -> Result<(), String> {
    resources::monitor(&app, on)
}

#[tauri::command]
pub fn get_resource_usage(app: AppHandle) -> Usage {
    resources::usage(&app)
}

/// Turns game mode on or off: while it is on, the browser saves resources whenever a game is open.
#[tauri::command]
pub fn set_game_mode(app: AppHandle, enabled: bool) {
    resources::game::set_enabled(&app, enabled);
}

/// The ultra performance level caps the processor like an open game does, accelerates idle tab
/// suspension and overlay release, and unloads background-only web apps.
#[tauri::command]
pub fn set_performance_level(app: AppHandle, ultra: bool) -> Result<(), String> {
    resources::memory_level::set_ultra_mode(&app, ultra);
    #[cfg(windows)]
    if ultra {
        let bg_app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::error_log::ignored(crate::window::web_apps::unload_background(
                &bg_app,
                super::web_apps::WebApp::Discord,
            ));
        });
    }
    let cap = if ultra {
        resources::game::GAME_CPU_PERCENT
    } else {
        0
    };
    resources::set_mode_cpu_cap(&app, cap).inspect_err(|error| {
        crate::error_log::warn(&format!(
            "Could not apply the processor cap of the ultra performance level: {error}"
        ));
    })
}

/// Puts the pages of the tabs in `low` at the low memory level and the ones in `normal` back at the normal one.
/// Used while a memory limit is on, for the tabs in the background that cannot be hibernated.
#[tauri::command]
pub fn set_tab_memory_levels(
    app: AppHandle,
    low: Vec<String>,
    normal: Vec<String>,
) -> Result<(), String> {
    let mut failed = Vec::new();
    for (ids, is_low) in [(&low, true), (&normal, false)] {
        for id in ids {
            if let Err(error) = resources::memory_level::set_tab_level(&app, id, is_low) {
                failed.push(format!("{id}: {error}"));
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Could not set the memory level of: {}",
            failed.join("; ")
        ))
    }
}
