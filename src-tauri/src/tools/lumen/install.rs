//! Checks GitHub for a newer Lumen, downloads it, verifies it and puts it in place.
use super::{
    bundle,
    releases::{self, Channel, Download},
    Version, FILES, FOLDER_PREFIX, SIGNED_FILE,
};
use std::{
    fs, io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::AppHandle;

const PROGRESS_EVENT: &str = "lumen-install-progress";
/// How long after start-up Spark first looks for a newer Lumen, so it does not slow the start.
const FIRST_CHECK: Duration = Duration::from_secs(90);
const NEXT_CHECKS: Duration = Duration::from_secs(6 * 60 * 60);

static BUSY: AtomicBool = AtomicBool::new(false);
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}

#[derive(Clone, serde::Serialize)]
struct Progress {
    received: u64,
    total: u64,
}

fn log(summary: &str, details: impl ToString) {
    let level = crate::error_log::Level::Warning;
    crate::error_log::report(level, "lumen", summary, &details.to_string());
}

/// Installs the newest Lumen of `channel` unless it is already there. With `retry`, a version that
/// failed before is tried again. Errors are stable codes for the interface (`lumen.*`).
pub async fn install(app: &AppHandle, channel: Channel, retry: bool) -> Result<(), String> {
    install_reporting(channel, retry, |progress| {
        crate::error_log::ignored(crate::security::emit_shell(app, PROGRESS_EVENT, progress));
    })
    .await
}

async fn install_reporting(
    channel: Channel,
    retry: bool,
    report: impl Fn(Progress),
) -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    let tools = super::tools_folder().ok_or("lumen.unavailable")?;
    if releases::ASSET.is_none() {
        return Err("lumen.unavailable".into());
    }
    let installed = blocking(super::current)
        .await?
        .and_then(|build| build.version);
    let list = fetch_list().await?;
    let newest = releases::newest(&list, channel).map_err(|e| {
        log("The list of Lumen releases could not be read", e);
        "lumen.network_error"
    })?;
    let Some(download) = newest else {
        // Nothing in this channel yet. A build installed from the other one keeps working.
        return installed.map(|_| ()).ok_or("lumen.no_release".into());
    };
    let refused = super::refused_in(tools) == Some(download.version);
    // Spark never goes back to an older version.
    if installed >= Some(download.version) || (refused && !retry) {
        return Ok(());
    }
    BUSY.store(true, Ordering::Release);
    let result = fetch_and_install(tools, &download, &report).await;
    BUSY.store(false, Ordering::Release);
    result
}

async fn fetch_and_install(
    tools: &Path,
    download: &Download,
    report: &impl Fn(Progress),
) -> Result<(), String> {
    let bytes = fetch_bundle(download, report).await?;
    let (tools, version) = (tools.to_path_buf(), download.version);
    blocking(move || {
        let result = put_in_place(&tools, version, &bytes);
        if result == Err("lumen.incompatible".into()) {
            super::refuse(&tools, version, "it needs a newer Spark");
        }
        result
    })
    .await?
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| {
            log("Installing Lumen stopped unexpectedly", e);
            "lumen.write_failed".to_string()
        })
}

async fn get(url: &str, overall: Duration) -> Result<reqwest::Response, String> {
    let failed = |error: String| {
        log(
            "Lumen could not be reached on GitHub",
            format!("{url}: {error}"),
        );
        "lumen.network_error".to_string()
    };
    let response = crate::network::http::client()
        .connect_timeout(Duration::from_secs(20))
        .timeout(overall)
        // GitHub refuses requests without one.
        .user_agent("SparkBrowser")
        .build()
        .map_err(|e| failed(e.to_string()))?
        .get(url)
        .send()
        .await
        .map_err(|e| failed(e.to_string()))?;
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(failed(response.status().to_string()))
    }
}

/// Reads a whole reply, refused past `limit`.
async fn read(
    mut response: reqwest::Response,
    limit: usize,
    mut received: impl FnMut(usize),
) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        log("A Lumen download was interrupted", e);
        "lumen.network_error"
    })? {
        if body.len() + chunk.len() > limit {
            log("A Lumen download is larger than expected", limit);
            return Err("lumen.corrupt".into());
        }
        body.extend_from_slice(&chunk);
        received(body.len());
    }
    Ok(body)
}

async fn fetch_list() -> Result<String, String> {
    let response = get(releases::RELEASES_URL, Duration::from_secs(30)).await?;
    let body = read(response, releases::MAX_LIST_BYTES, |_| {}).await?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

async fn fetch_bundle(download: &Download, report: &impl Fn(Progress)) -> Result<Vec<u8>, String> {
    let total = download.bytes;
    let response = get(&download.url, Duration::from_secs(30 * 60)).await?;
    let limit = usize::try_from(total).map_err(|_| "lumen.corrupt")?;
    let mut shown = Instant::now();
    report(Progress { received: 0, total });
    let body = read(response, limit, |received| {
        if shown.elapsed() > Duration::from_millis(150) {
            shown = Instant::now();
            let received = received as u64;
            report(Progress { received, total });
        }
    })
    .await?;
    let received = body.len() as u64;
    report(Progress { received, total });
    Ok(body)
}

/// Checks the download and moves its files in place as one folder, so a build is whole or absent.
fn put_in_place(tools: &Path, version: Version, bytes: &[u8]) -> Result<(), String> {
    let bundle = bundle::open(bytes).map_err(|e| {
        log("A Lumen download was refused", e);
        "lumen.corrupt"
    })?;
    if bundle.version != version {
        log("A Lumen download holds another version", bundle.version);
        return Err("lumen.corrupt".into());
    }
    if !bundle.is_compatible() {
        return Err("lumen.incompatible".into());
    }
    // Each process has its own: several profiles share the tools folder.
    let staging = tools.join(format!("lumen-download-{}", std::process::id()));
    let folder = tools.join(format!("{FOLDER_PREFIX}{version}"));
    let placed = write_files(&staging, &bundle, bytes).and_then(|()| {
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        fs::rename(&staging, &folder)
    });
    if let Err(error) = placed {
        log("Lumen could not be written", error);
        if staging.exists() {
            crate::error_log::ignored(fs::remove_dir_all(&staging));
        }
        return Err("lumen.write_failed".into());
    }
    if super::refused_in(tools) == Some(version) {
        crate::error_log::ignored(fs::remove_file(tools.join(super::REFUSED)));
    }
    crate::error_log::report(
        crate::error_log::Level::Info,
        "lumen",
        "Lumen was downloaded and installed",
        &version.to_string(),
    );
    remove_old_builds(tools);
    Ok(())
}

fn write_files(staging: &Path, bundle: &bundle::Bundle<'_>, signed: &[u8]) -> io::Result<()> {
    if staging.exists() {
        fs::remove_dir_all(staging)?;
    }
    fs::create_dir_all(staging)?;
    let named = FILES.iter().copied().zip(bundle.files);
    for (name, data) in named.chain([(SIGNED_FILE, signed)]) {
        let mut file = fs::File::create_new(staging.join(name))?;
        io::Write::write_all(&mut file, data)?;
        file.sync_all()?;
    }
    #[cfg(unix)]
    for name in &FILES[..bundle::PROGRAMS] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(staging.join(name), fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Keeps the newest usable build and the one before it. One still open on Windows goes after a
/// later download.
fn remove_old_builds(tools: &Path) {
    let mut kept = super::builds_in(tools);
    kept.truncate(2);
    for build in super::folders_in(tools) {
        if !kept.contains(&build) {
            crate::error_log::ignored(fs::remove_dir_all(build.1));
        }
    }
}

/// While the experiment is on and Lumen is installed, keeps it up to date in the background. A new
/// version is used the next time Lumen opens.
pub fn update_in_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            check_once(&app).await;
            tokio::time::sleep(NEXT_CHECKS).await;
        }
    });
}

async fn check_once(app: &AppHandle) {
    let channel = match crate::commands::lumen::update_preferences(app).await {
        Ok((true, channel)) => channel,
        Ok((false, _)) => return,
        Err(error) => return log("The Lumen preferences could not be read", error),
    };
    let build = blocking(super::current).await.ok().flatten();
    if build.is_some_and(|build| build.version.is_some()) {
        // Failures are already in the log; the next check tries again.
        crate::error_log::ignored(install(app, channel, false).await);
    }
}

/// Removes every Lumen build. Close the open views first: Windows keeps running programs.
pub async fn remove() -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    let tools = super::tools_folder().ok_or("lumen.unavailable")?;
    blocking(move || {
        *crate::error_log::lock(&super::VERIFIED) = None;
        for (_, folder) in super::folders_in(tools) {
            if let Err(error) = fs::remove_dir_all(&folder) {
                log(
                    "Lumen could not be removed",
                    format!("{}: {error}", folder.display()),
                );
                return Err("lumen.write_failed".to_string());
            }
        }
        if tools.join(super::REFUSED).exists() {
            crate::error_log::ignored(fs::remove_file(tools.join(super::REFUSED)));
        }
        Ok(())
    })
    .await?
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Installs the newest published Lumen, for the end-to-end test of `crate::lumen`.
    pub async fn install_published(data: &Path) -> Result<(), String> {
        super::super::init(data);
        install_reporting(Channel::Beta, false, |_| {}).await
    }

    #[test]
    fn an_unsigned_download_leaves_nothing_behind() {
        let tools = tempfile::tempdir().unwrap();
        let (file, _) = bundle::tests::signed(b"LUP1win64");
        assert_eq!(
            put_in_place(tools.path(), Version(1, 0, 0), &file),
            Err("lumen.corrupt".into())
        );
        assert_eq!(fs::read_dir(tools.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_previous_build_is_kept_and_older_ones_go() {
        let tools = tempfile::tempdir().unwrap();
        for name in ["lumen-0.1.0", "lumen-0.2.0", "lumen-0.10.0"] {
            fs::create_dir(tools.path().join(name)).unwrap();
        }
        remove_old_builds(tools.path());
        assert!(!tools.path().join("lumen-0.1.0").exists());
        assert!(tools.path().join("lumen-0.2.0").exists());

        // A refused build does not take the place of a usable one.
        fs::create_dir(tools.path().join("lumen-0.11.0")).unwrap();
        super::super::refuse(tools.path(), Version(0, 11, 0), "test");
        remove_old_builds(tools.path());
        assert!(!tools.path().join("lumen-0.11.0").exists());
        assert!(tools.path().join("lumen-0.2.0").exists());
    }
}
