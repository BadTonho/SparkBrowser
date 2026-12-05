mod http;
#[cfg(any(windows, target_os = "linux"))]
mod installer;
pub mod model;
#[cfg(any(windows, target_os = "linux", test))]
mod releases;
mod service;
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) mod staged;
#[cfg(any(windows, target_os = "linux"))]
pub use installer::{download, install};
pub use service::UpdateService;

/// Updates only exist for the installed Windows x64 release and the Linux x64 AppImage, and only the
/// Default profile installs them: two profiles open at once must not run the same installer.
pub(crate) fn platform_supported(app: &tauri::AppHandle) -> bool {
    cfg!(not(debug_assertions))
        && self_updating_package(
            tauri::utils::platform::bundle_type(),
            std::env::var_os("APPIMAGE").map(std::path::PathBuf::from),
        )
        && app.config().identifier == "org.spark.browser"
        && !is_portable()
        && crate::profile::is_default_profile(app)
}

/// Whether this copy of Spark can replace itself. On Windows x64 it is the installed release (the
/// installer runs). On Linux x64 only an AppImage can: the update replaces the file `$APPIMAGE` names,
/// so that file must exist. A .deb or .rpm belongs to the system's package manager, and a bare binary
/// (the portable archive) has no package to replace.
fn self_updating_package(
    bundle: Option<tauri::utils::config::BundleType>,
    appimage: Option<std::path::PathBuf>,
) -> bool {
    if !cfg!(target_arch = "x86_64") {
        return false;
    }
    if cfg!(windows) {
        return true;
    }
    cfg!(target_os = "linux") && appimage_updatable(bundle, appimage.as_deref())
}

/// The Linux part of [`self_updating_package`], apart so it can be tested on any system.
fn appimage_updatable(
    bundle: Option<tauri::utils::config::BundleType>,
    appimage: Option<&std::path::Path>,
) -> bool {
    bundle == Some(tauri::utils::config::BundleType::AppImage)
        && appimage.is_some_and(|path| path.is_file())
}

/// The portable zip ships a `portable.txt` next to the executable. Updates run the installer, which
/// would turn a portable copy into an installed one, so a portable copy does not update itself.
pub(crate) fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("portable.txt")))
        .is_some_and(|marker| marker.is_file())
}

/// Installs an update that was downloaded in the background, before the previous session is restored.
/// Returns when there is nothing to install (or it could not be installed); on success the installer
/// (Windows) or the new AppImage (Linux) takes over and this process exits.
pub fn install_staged_at_startup(app: &tauri::AppHandle, conn: &rusqlite::Connection) {
    #[cfg(any(windows, target_os = "linux"))]
    {
        use tauri::Manager;
        if !platform_supported(app)
            || app
                .try_state::<crate::private_session::PrivateRole>()
                .is_some_and(|role| role.is_private())
        {
            return;
        }
        let version = app.package_info().version.to_string();
        let Ok((channel, _)) =
            crate::database::updates_repo::load(conn, model::UpdateChannel::initial(&version))
        else {
            return;
        };
        let auto_update = crate::database::updates_repo::load_auto_update(conn).unwrap_or(true);
        if let Err(error) = staged::install_pending(app, &version, channel, auto_update) {
            crate::error_log::warn(&format!("Staged update was not installed: {error}"));
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (app, conn);
}

pub fn initialize_crypto() {
    #[cfg(any(windows, target_os = "linux"))]
    crate::error_log::ignored(rustls::crypto::ring::default_provider().install_default());
}

pub(crate) fn validate_restart(
    tabs: &[crate::state::tab_model::TabInfo],
    pending_downloads: bool,
    confirmed_activity: bool,
) -> Result<(), String> {
    if pending_downloads {
        return Err("Finish or cancel active downloads before installing the update.".into());
    }
    if tabs.iter().any(|tab| tab.activity.downloading) {
        return Err("A page download is still active. Finish it before updating.".into());
    }
    if !confirmed_activity
        && tabs.iter().any(|tab| {
            tab.activity.dirty_form || tab.activity.playing_media || tab.activity.picture_in_picture
        })
    {
        return Err(
            "Confirm closing pages with edited forms or playing media before updating.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn restart_revalidates_downloads_and_requires_explicit_activity_confirmation() {
        let mut tab = crate::state::tab_model::TabInfo::new_default(
            "test".into(),
            "https://example.test".into(),
            true,
        );
        assert!(super::validate_restart(&[tab.clone()], true, true).is_err());
        tab.activity.dirty_form = true;
        assert!(super::validate_restart(&[tab.clone()], false, false).is_err());
        assert!(super::validate_restart(&[tab.clone()], false, true).is_ok());
        tab.activity.dirty_form = false;
        tab.activity.playing_media = true;
        assert!(super::validate_restart(&[tab.clone()], false, false).is_err());
        tab.activity.downloading = true;
        assert!(super::validate_restart(&[tab], false, true).is_err());
    }

    #[test]
    fn only_an_appimage_whose_file_exists_updates_itself_on_linux() {
        use tauri::utils::config::BundleType;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Spark.AppImage");
        std::fs::write(&file, b"\x7fELF").unwrap();
        assert!(super::appimage_updatable(
            Some(BundleType::AppImage),
            Some(&file)
        ));
        assert!(
            !super::appimage_updatable(Some(BundleType::AppImage), None),
            "no $APPIMAGE: nothing to replace"
        );
        assert!(
            !super::appimage_updatable(Some(BundleType::AppImage), Some(dir.path())),
            "$APPIMAGE must name a file"
        );
        assert!(!super::appimage_updatable(
            Some(BundleType::AppImage),
            Some(&dir.path().join("gone.AppImage"))
        ));
        for package in [Some(BundleType::Deb), Some(BundleType::Rpm), None] {
            assert!(
                !super::appimage_updatable(package, Some(&file)),
                "a .deb, an .rpm or a bare binary belongs to its package manager or to nobody"
            );
        }
    }
}
