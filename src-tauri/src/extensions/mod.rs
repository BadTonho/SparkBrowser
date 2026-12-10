pub mod crx;
pub mod crx_verify;
mod io;
pub mod manifest;
pub mod pages;
pub mod popup;
pub mod storage;
pub mod types;
pub mod updates;

#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows as platform;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux as platform;

use crate::database::extensions_repo::{self, ExtensionRecord};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri::Manager;
use types::{ExtensionAction, ExtensionDetails, ExtensionManifest};

pub(crate) fn ensure_supported() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        Err("Browser extensions are not supported on Linux yet".into())
    } else {
        Ok(())
    }
}

pub(crate) fn with_database<T>(
    app: &AppHandle,
    op: impl FnOnce(&rusqlite::Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    op(db.as_ref().ok_or("Database is not ready")?)
}

/// Serializes changes to extensions: an install, a toggle or a removal and the sync of a new tab's
/// profile never run at the same time, so a sync cannot remove an extension that is being installed.
/// It is an async lock: waiting for it never blocks the interface thread.
pub(crate) async fn operation_lock() -> tokio::sync::MutexGuard<'static, ()> {
    static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    LOCK.lock().await
}

/// One installed extension, as every profile must hold it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Wanted {
    pub id: String,
    pub path: String,
    pub enabled: bool,
}

/// What every profile must hold, from the database: the installed extensions, and the ids Spark
/// retired, which are the only ones a profile may lose.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Desired {
    pub installed: Vec<Wanted>,
    pub retired: Vec<String>,
}

pub(crate) fn desired(app: &AppHandle) -> Result<Desired, String> {
    let desired = with_database(app, |conn| {
        Ok(Desired {
            installed: extensions_repo::get_all(conn)?
                .into_iter()
                .map(|record| Wanted {
                    id: record.id,
                    path: record.path,
                    enabled: record.enabled,
                })
                .collect(),
            retired: extensions_repo::retired_ids(conn)?,
        })
    })?;
    pages::remember(
        desired
            .installed
            .iter()
            .filter(|extension| extension.enabled)
            .map(|extension| extension.id.clone()),
    );
    Ok(desired)
}

/// Applies the database to every open profile. Failures are logged by the platform with the
/// profile and the step; the first one is returned.
async fn apply_everywhere(app: &AppHandle) -> Result<(), String> {
    platform::reconcile_all(app, &desired(app)?).await
}

/// Where an extension being installed comes from, which decides the name of its managed folder.
#[derive(Clone, Copy)]
enum Origin {
    /// A folder the person picked, or one already in managed storage.
    Folder,
    /// A `.zip` or `.crx` file the person picked, extracted to a temporary folder.
    Archive,
    /// A package of the Chrome Web Store, verified as the extension asked for. Only these are
    /// recorded as store extensions, which are updated from the store and restored from backups.
    Store,
}

fn short_hash(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(seed.as_bytes())[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The managed folder of an extension. The engine derives the id of an unpacked extension from its
/// manifest `key` or, without one, from the folder path, so a stable folder keeps the same id (and
/// the extension's data) when it is installed again or updated:
/// - with a `key`: the id it gives, which is the Chrome Web Store id for store packages;
/// - a picked folder: a hash of where it was picked from;
/// - an archive: a hash of the extension name, so a newer `.zip` of it replaces the old one.
fn install_folder_name(
    origin: Origin,
    source: &Path,
    manifest: &ExtensionManifest,
    manifest_raw: &str,
) -> String {
    if let Some(id) = manifest::manifest_key_id(manifest_raw) {
        return id;
    }
    let seed = match origin {
        Origin::Folder => format!(
            "folder:{}",
            source
                .canonicalize()
                .unwrap_or_else(|_| source.to_path_buf())
                .to_string_lossy()
                .to_lowercase()
        ),
        Origin::Archive | Origin::Store => format!("archive:{}", manifest.name),
    };
    format!("local-{}", short_hash(&seed))
}

/// Loads an unpacked extension folder, validates its manifest, copies it to persistent storage if needed,
/// registers it with the underlying browser engine, and saves it into the SQLite database.
pub async fn load_unpacked_extension(
    app: &AppHandle,
    source_dir: &Path,
) -> Result<ExtensionDetails, String> {
    let _operation = operation_lock().await;
    install_directory(app, source_dir, Origin::Folder, true).await
}

/// Installs a folder; the caller holds `operation_lock`. The extension is copied to a work folder
/// first and only then put in place of an installed copy, so a failed install or update keeps the
/// copy that worked. `enabled` is the state it is recorded with: an update keeps the current one.
async fn install_directory(
    app: &AppHandle,
    source_dir: &Path,
    origin: Origin,
    enabled: bool,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let source_dir = source_dir.to_path_buf();
    let worker_app = app.clone();
    let (manifest, manifest_raw, installed_path, replaced) = io::run(move || {
        if !source_dir.exists() || !source_dir.is_dir() {
            return Err(format!(
                "Directory does not exist: {}",
                source_dir.display()
            ));
        }

        let (manifest, manifest_raw) = manifest::read_manifest_from_directory(&source_dir)?;
        crx::check_minimum_version(
            manifest.minimum_chrome_version.as_deref(),
            crx::engine_version().as_deref(),
        )?;

        let extensions_base = storage::extensions_dir(&worker_app)?;
        storage::clean_leftovers(&extensions_base);

        // A persistent copy in app_data_dir/extensions/<folder> is made BEFORE registering with the
        // engine, so WebView2 never points to a temporary directory that will be deleted.
        let folder = install_folder_name(origin, &source_dir, &manifest, &manifest_raw);
        let target = extensions_base.join(folder);
        let staging = storage::stage(&extensions_base, &source_dir)?;
        let replaced = target.exists();
        if let Err(error) = storage::replace_dir(&staging, &target) {
            crate::error_log::ignored(std::fs::remove_dir_all(&staging));
            return Err(error);
        }
        Ok((manifest, manifest_raw, target, replaced))
    })
    .await?;

    // Register persistent directory with browser engine (WebView2 on Windows, stub/bridge on Linux).
    // An extension that stays off is not loaded at all: syncing the profiles records it as off.
    let key_id = manifest::manifest_key_id(&manifest_raw);
    // An update of an extension that is on: every profile running it loads the new files again,
    // under the id it already has (the key's, or the one recorded for this folder).
    let running_id = if replaced && enabled {
        let path = installed_path.to_string_lossy().to_string();
        key_id.clone().or(with_database(app, |conn| {
            Ok(extensions_repo::get_all(conn)?
                .into_iter()
                .find(|record| record.path == path)
                .map(|record| record.id))
        })?)
    } else {
        None
    };
    let engine_id = match (&key_id, enabled, running_id) {
        (Some(id), false, _) => id.clone(),
        (_, true, Some(id)) => {
            // Each failed profile is logged; syncing adds it where it is missing.
            crate::error_log::ignored(
                platform::reload_everywhere(app, &installed_path.to_string_lossy(), &id).await,
            );
            id
        }
        _ => platform::add_browser_extension(app, &installed_path.to_string_lossy()).await?,
    };
    let extension_id = if engine_id.is_empty() {
        installed_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("ext")
            .to_string()
    } else {
        engine_id
    };
    if let Some(expected) = manifest::manifest_key_id(&manifest_raw) {
        if expected != extension_id {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "The engine gave an extension an id different from its manifest key",
                &format!("{}: expected {expected}, got {extension_id}", manifest.name),
            );
        }
    }

    let path = installed_path.to_string_lossy().to_string();
    forget_replaced_ids(app, &path, &extension_id)?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    // The database keeps readable names (backups list them); the panel localizes again on display.
    let language = interface_language(app);
    let mut readable = manifest.clone();
    manifest::localize(&installed_path, &mut readable, &manifest_raw, &language);
    let record = ExtensionRecord {
        id: extension_id.clone(),
        name: readable.name,
        version: manifest.version.clone(),
        description: readable.description.unwrap_or_default(),
        path,
        enabled,
        store_id: match origin {
            Origin::Store => key_id.clone(),
            Origin::Folder | Origin::Archive => None,
        },
        manifest_json: manifest_raw,
        installed_at: now,
    };

    with_database(app, |conn| extensions_repo::save(conn, &record))?;
    // The other open profiles get it too (and lose an earlier id of it); a failure there is logged
    // and retried when one of their tabs is created.
    crate::error_log::ignored(apply_everywhere(app).await);

    to_extension_details(&installed_path, &record, &manifest, &language)
}

/// An earlier install of the same folder under another id (the engine id changes when the manifest
/// gains a `key`) leaves the database, so it is not listed twice; syncing the profiles then removes
/// it from the engine.
fn forget_replaced_ids(app: &AppHandle, path: &str, keep_id: &str) -> Result<(), String> {
    with_database(app, |conn| {
        for record in extensions_repo::get_all(conn)? {
            if record.path == path && record.id != keep_id {
                extensions_repo::delete(conn, &record.id)?;
            }
        }
        Ok(())
    })
}

/// Downloads and installs an extension directly from a Chrome Web Store URL or ID.
pub async fn install_from_webstore(
    app: &AppHandle,
    url_or_id: &str,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let id = crx::parse_webstore_id(url_or_id)
        .ok_or_else(|| "Invalid Chrome Web Store URL or Extension ID".to_string())?;

    let _operation = operation_lock().await;
    store_install(app, &id, true).await
}

/// Downloads, verifies and installs store extension `id`; the caller holds `operation_lock`. The
/// installed copy is only replaced once the new package has passed every check.
async fn store_install(
    app: &AppHandle,
    id: &str,
    enabled: bool,
) -> Result<ExtensionDetails, String> {
    let extracted = fetch_store_package(id).await?;
    // The manifest now has the package key, so the folder is named after the store id.
    install_directory(app, extracted.path(), Origin::Store, enabled).await
}

/// Downloads store extension `id`, checks that it is a signed package of exactly that extension
/// and extracts it to a temporary folder.
async fn fetch_store_package(id: &str) -> Result<tempfile::TempDir, String> {
    let download_id = id.to_string();
    let bytes = io::run(move || crx::download_webstore_crx(&download_id)).await?;
    let expected = id.to_string();
    io::run(move || {
        crx::verify_webstore_package(&bytes, &expected)?;
        let temp_dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        crx::extract_crx_or_zip(&bytes, temp_dir.path(), Some(&expected))?;
        Ok(temp_dir)
    })
    .await
}

/// Installs store extension `id` that a web page asked for (the Chrome Web Store's "Add to
/// Chrome"), as Chrome does: the package is downloaded and checked first, then the person is asked,
/// with the extension's name and what it may access, before anything is installed. Returns `None`
/// when the person declines.
pub async fn install_from_page(
    app: &AppHandle,
    id: &str,
) -> Result<Option<ExtensionDetails>, String> {
    ensure_supported()?;
    let extracted = fetch_store_package(id).await?;
    let folder = extracted.path().to_path_buf();
    let (mut manifest, manifest_raw) =
        io::run(move || manifest::read_manifest_from_directory(&folder)).await?;
    let language = interface_language(app);
    manifest::localize(extracted.path(), &mut manifest, &manifest_raw, &language);
    let mut access = manifest.permissions.clone();
    access.extend(manifest.host_permissions.iter().cloned());
    if !confirm_install(app, &manifest.name, &access, &language).await? {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "extensions",
            &format!("The installation of {id} asked by a page was declined"),
            &manifest.name,
        );
        return Ok(None);
    }
    let _operation = operation_lock().await;
    install_directory(app, extracted.path(), Origin::Store, true)
        .await
        .map(Some)
}

/// The text of the question asked before a page installs an extension.
fn install_question(name: &str, access: &[String], language: &str) -> (String, String, String) {
    let portuguese = language == "pt-BR";
    let title = if portuguese {
        format!("Adicionar \"{name}\"?")
    } else {
        format!("Add \"{name}\"?")
    };
    let mut body = if portuguese {
        format!("Uma página pediu para instalar a extensão \"{name}\" no Spark.")
    } else {
        format!("A page asked to install the extension \"{name}\" in Spark.")
    };
    if !access.is_empty() {
        body.push_str(if portuguese {
            "\n\nEla pede acesso a:\n"
        } else {
            "\n\nIt asks for access to:\n"
        });
        for item in access.iter().take(20) {
            body.push_str(&format!("• {item}\n"));
        }
        if access.len() > 20 {
            body.push_str(&if portuguese {
                format!("… e mais {}\n", access.len() - 20)
            } else {
                format!("… and {} more\n", access.len() - 20)
            });
        }
    }
    let add = if portuguese {
        "Adicionar extensão"
    } else {
        "Add extension"
    };
    (title, body, add.into())
}

/// Asks the person whether to install the extension a page asked for.
async fn confirm_install(
    app: &AppHandle,
    name: &str,
    access: &[String],
    language: &str,
) -> Result<bool, String> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let (title, body, add) = install_question(name, access, language);
    let cancel = if language == "pt-BR" {
        "Cancelar"
    } else {
        "Cancel"
    }
    .to_string();
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .message(body)
            .title(title)
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(add, cancel));
        if let Some(window) = app.get_window(crate::state::tab_model::MAIN_WINDOW_ID) {
            dialog = dialog.parent(&window);
        }
        dialog.blocking_show()
    })
    .await
    .map_err(|e| format!("The installation question could not be shown: {e}"))
}

/// Installs an extension from a local `.crx` or `.zip` archive.
pub async fn install_from_archive(
    app: &AppHandle,
    archive_path: &Path,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let archive_path = archive_path.to_path_buf();
    let temp_dir = io::run(move || {
        let bytes = crx::read_archive(&archive_path)?;
        let temp_dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        crx::extract_crx_or_zip(&bytes, temp_dir.path(), None)?;
        Ok(temp_dir)
    })
    .await?;

    let _operation = operation_lock().await;
    install_directory(app, temp_dir.path(), Origin::Archive, true).await
}

/// Retrieves all installed extensions from the database and constructs full details.
pub fn get_installed_extensions(app: &AppHandle) -> Result<Vec<ExtensionDetails>, String> {
    ensure_supported()?;
    let records = with_database(app, extensions_repo::get_all)?;
    let language = interface_language(app);

    let mut details = Vec::new();
    for rec in records {
        let manifest =
            manifest::parse_manifest(&rec.manifest_json).unwrap_or_else(|_| ExtensionManifest {
                manifest_version: 2,
                name: rec.name.clone(),
                version: rec.version.clone(),
                description: Some(rec.description.clone()),
                permissions: Vec::new(),
                host_permissions: Vec::new(),
                action: None,
                options_page: None,
                icons: std::collections::HashMap::new(),
                minimum_chrome_version: None,
            });

        let path = PathBuf::from(&rec.path);
        if let Ok(item) = to_extension_details(&path, &rec, &manifest, &language) {
            details.push(item);
        }
    }
    Ok(details)
}

/// Opens the options page of extension `id` as a new tab of browser window `window_id`.
pub async fn open_options(app: &AppHandle, window_id: &str, id: &str) -> Result<(), String> {
    ensure_supported()?;
    let record =
        with_database(app, |conn| extensions_repo::get(conn, id))?.ok_or("Extension not found")?;
    if !record.enabled {
        return Err("The extension is turned off".into());
    }
    let options = manifest::parse_manifest(&record.manifest_json)?
        .options_page
        .ok_or("This extension has no options page")?;
    let url = popup::page_url(id, &options)?;
    crate::state::session_ops::tabs::open_extension_page(app, window_id, url).await
}

/// Turns an extension on or off in every open profile.
pub async fn toggle_extension(app: &AppHandle, id: &str, enabled: bool) -> Result<(), String> {
    ensure_supported()?;
    let _operation = operation_lock().await;
    with_database(app, |conn| extensions_repo::get(conn, id))?.ok_or("Extension not found")?;
    with_database(app, |conn| extensions_repo::set_enabled(conn, id, enabled))?;
    apply_everywhere(app).await
}

/// Removes an extension from the database, every open profile and the disk. Once it has left the
/// database it is uninstalled: a profile that could not drop it yet drops it when one of its tabs
/// is created, and a folder the engine still holds is deleted at the next start
/// (`clean_storage`), so neither is reported as a failed removal.
pub async fn remove_extension(app: &AppHandle, id: &str) -> Result<(), String> {
    ensure_supported()?;
    let _operation = operation_lock().await;
    let record =
        with_database(app, |conn| extensions_repo::get(conn, id))?.ok_or("Extension not found")?;
    with_database(app, |conn| extensions_repo::delete(conn, id))?;
    // Each failed step is logged with its profile.
    crate::error_log::ignored(apply_everywhere(app).await);
    let worker_app = app.clone();
    let path = record.path.clone();
    if let Err(error) =
        io::run(move || storage::remove_extension_dir(&worker_app, Path::new(&path))).await
    {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "extensions",
            &format!("The folder of removed extension {id} is deleted at the next start"),
            &format!("{}: {error}", record.path),
        );
    }
    Ok(())
}

/// Deletes, in the background, extension folders no installed extension uses: those of extensions
/// whose folder was still held by the engine when they were removed. Starts with the browser,
/// before profiles load extensions, and holds `operation_lock` so an install that has put its
/// folder in place but not yet recorded it is never mistaken for one of them.
pub fn clean_storage(app: &AppHandle, conn: &rusqlite::Connection) {
    if ensure_supported().is_err() {
        return;
    }
    // Until the database is handed to the browser state no install can run, so this list holds.
    let at_start: Vec<String> = match extensions_repo::get_all(conn) {
        Ok(records) => records.into_iter().map(|record| record.path).collect(),
        Err(error) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "Unused extension folders were not cleaned: the installed list could not be read",
                &error,
            );
            return;
        }
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _operation = operation_lock().await;
        let kept = with_database(&app, extensions_repo::get_all)
            .map(|records| records.into_iter().map(|record| record.path).collect())
            .unwrap_or(at_start);
        let worker_app = app.clone();
        let cleaned = io::run(move || {
            let base = storage::extensions_dir(&worker_app)?;
            storage::clean_leftovers(&base);
            storage::remove_orphans(&base, &kept);
            Ok(())
        })
        .await;
        if let Err(error) = cleaned {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "Unused extension folders were not cleaned",
                &error,
            );
        }
    });
}

/// Retrieves action/popup info for an installed extension.
pub fn get_extension_action(app: &AppHandle, id: &str) -> Result<Option<ExtensionAction>, String> {
    let rec = with_database(app, |conn| extensions_repo::get(conn, id))?
        .ok_or_else(|| format!("Extension {} not found", id))?;

    let manifest = manifest::parse_manifest(&rec.manifest_json)?;
    Ok(manifest.action)
}

/// The interface language (`en` or `pt-BR`), in which extension names and descriptions are shown.
fn interface_language(app: &AppHandle) -> String {
    crate::window::new_tab::interface_language(app)
}

fn to_extension_details(
    dir: &Path,
    record: &ExtensionRecord,
    manifest: &ExtensionManifest,
    language: &str,
) -> Result<ExtensionDetails, String> {
    let mut manifest = manifest.clone();
    manifest::localize(dir, &mut manifest, &record.manifest_json, language);
    let manifest = &manifest;
    let icon_data_url = manifest::find_best_icon_url(dir, manifest);

    // Extension pages are addressed as `chrome-extension://<id>/<page>`, where the engine gives them
    // the extension APIs; a path on disk would load without them.
    let page = |page: &String| {
        popup::page_url(&record.id, page)
            .map(|url| url.to_string())
            .ok()
    };
    let popup_url = manifest
        .action
        .as_ref()
        .and_then(|a| a.default_popup.as_ref())
        .and_then(page);
    let options_url = manifest.options_page.as_ref().and_then(page);

    let mut permissions = manifest.permissions.clone();
    permissions.extend(manifest.host_permissions.clone());

    Ok(ExtensionDetails {
        id: record.id.clone(),
        name: manifest.name.clone(),
        version: record.version.clone(),
        description: manifest.description.clone().unwrap_or_default(),
        path: record.path.clone(),
        enabled: record.enabled,
        installed_at: record.installed_at,
        icon_data_url,
        popup_url,
        options_url,
        permissions,
        limitations: manifest::limitations(&record.manifest_json)
            .into_iter()
            .map(String::from)
            .collect(),
    })
}
