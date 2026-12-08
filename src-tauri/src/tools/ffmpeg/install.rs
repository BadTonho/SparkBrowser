//! Downloads, checks, installs and removes Spark's FFmpeg.
use super::{manifest::Asset, Signed};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

/// The program unpacked is never allowed past this size.
const MAX_PROGRAM_BYTES: u64 = 512 * 1024 * 1024;
const PROGRESS_EVENT: &str = "ffmpeg-install-progress";

/// How long after start-up Spark looks for a newer build, so it does not slow the start.
const UPDATE_DELAY: Duration = Duration::from_secs(90);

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

pub fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()))
}

fn log(summary: &str, details: &str) {
    crate::error_log::report(crate::error_log::Level::Error, "ffmpeg", summary, details);
}

/// Downloads and installs the newest FFmpeg build when it is not installed yet, sending the progress
/// to the browser interface. Requests made while a download runs wait for it. Errors are stable
/// codes for the interface (`ffmpeg.*`).
pub async fn install(app: &AppHandle) -> Result<(), String> {
    install_reporting(|progress| {
        crate::error_log::ignored(crate::security::emit_shell(app, PROGRESS_EVENT, progress));
    })
    .await
}

async fn install_reporting(report: impl Fn(Progress)) -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    let latest = refresh().await.ok_or("ffmpeg.unavailable")?;
    if up_to_date(latest.manifest.serial).await {
        return Ok(());
    }
    let asset = latest
        .manifest
        .asset()
        .cloned()
        .ok_or("ffmpeg.unavailable")?;
    let tools = super::tools_folder().ok_or("ffmpeg.unavailable")?.clone();
    let folder = tools.join(latest.manifest.folder_name());
    let program = folder.join(super::program_name());
    BUSY.store(true, Ordering::Release);
    let result = download_and_install(&report, asset, latest.text, &tools, &folder, &program).await;
    BUSY.store(false, Ordering::Release);
    let download = tools.join("ffmpeg-download.part");
    if download.exists() {
        crate::error_log::ignored(fs::remove_file(&download));
    }
    match &result {
        Ok(()) => crate::error_log::report(
            crate::error_log::Level::Info,
            "ffmpeg",
            "FFmpeg was downloaded and installed",
            &latest.manifest.folder_name(),
        ),
        Err(code) => log("FFmpeg could not be installed", code),
    }
    result
}

/// Spark's FFmpeg is installed, unchanged and from a manifest at least as new as `serial`.
async fn up_to_date(serial: u64) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        super::program().is_some()
            && super::installed().is_some_and(|build| build.manifest.serial >= serial)
    })
    .await
    .unwrap_or(false)
}

/// Looks for a newer signed manifest and keeps it. Returns the newest one Spark knows, which is the
/// one built into it when the tools repository cannot be reached.
async fn refresh() -> Option<Signed> {
    let known = tauri::async_runtime::spawn_blocking(super::latest_known)
        .await
        .ok()
        .flatten();
    let text = match fetch_manifest().await {
        Ok(text) => text,
        Err(error) => {
            super::warn(
                "FFmpeg: the manifest could not be checked for a newer build",
                &error,
            );
            return known;
        }
    };
    let fetched = match super::manifest::verify(&text) {
        Ok(manifest) => manifest,
        Err(error) => {
            super::warn("FFmpeg: the published manifest was refused", &error);
            return known;
        }
    };
    let known_serial = known.as_ref().map_or(0, |known| known.manifest.serial);
    if fetched.serial < known_serial {
        super::warn(
            "FFmpeg: the published manifest is older than one Spark already has; it is ignored",
            &format!("{} < {known_serial}", fetched.serial),
        );
        return known;
    }
    if fetched.serial == known_serial {
        return known;
    }
    if let Some(tools) = super::tools_folder() {
        if let Err(error) = save_latest(tools, &text).await {
            super::warn("FFmpeg: the newer manifest could not be saved", &error);
        }
    }
    Some(Signed {
        manifest: fetched,
        text,
    })
}

async fn save_latest(tools: &Path, text: &str) -> Result<(), String> {
    tokio::fs::create_dir_all(tools)
        .await
        .map_err(|e| e.to_string())?;
    let partial = tools.join("ffmpeg-manifest.part");
    tokio::fs::write(&partial, text)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::rename(&partial, tools.join(super::LATEST_MANIFEST))
        .await
        .map_err(|e| e.to_string())
}

fn http_client(overall: Duration) -> Result<reqwest::Client, String> {
    crate::network::http::client()
        .connect_timeout(Duration::from_secs(20))
        .timeout(overall)
        .build()
        .map_err(|e| {
            log("FFmpeg: the HTTP client could not be built", &e.to_string());
            "ffmpeg.network_error".to_string()
        })
}

/// The published manifest, as text, refused past `MAX_MANIFEST_BYTES`.
async fn fetch_manifest() -> Result<String, String> {
    let url = super::manifest::MANIFEST_URL;
    let mut response = http_client(Duration::from_secs(30))?
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{url}: {}", response.status()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        body.extend_from_slice(&chunk);
        if body.len() > super::manifest::MAX_MANIFEST_BYTES {
            return Err(format!("{url}: the manifest is too large"));
        }
    }
    String::from_utf8(body).map_err(|e| format!("{url}: {e}"))
}

async fn download_and_install(
    report: &impl Fn(Progress),
    asset: Asset,
    manifest_text: String,
    tools: &Path,
    folder: &Path,
    program: &Path,
) -> Result<(), String> {
    tokio::fs::create_dir_all(tools).await.map_err(|e| {
        log(
            "FFmpeg: the tools folder could not be created",
            &e.to_string(),
        );
        "ffmpeg.write_failed"
    })?;
    let download = tools.join("ffmpeg-download.part");
    let compressed_hash = fetch(report, &asset, &download).await?;
    if compressed_hash != asset.sha256 {
        log(
            "FFmpeg: the download does not match the hash in its signed manifest",
            &compressed_hash,
        );
        return Err("ffmpeg.corrupt".into());
    }
    let (download, folder, program, tools) = (
        download,
        folder.to_path_buf(),
        program.to_path_buf(),
        tools.to_path_buf(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        unpack(
            &asset.program_sha256,
            &manifest_text,
            &download,
            &folder,
            &program,
            &tools,
        )
    })
    .await
    .map_err(|e| {
        log("FFmpeg: unpacking stopped unexpectedly", &e.to_string());
        "ffmpeg.write_failed".to_string()
    })?
}

/// Writes the download to `target` and returns its SHA-256.
async fn fetch(report: &impl Fn(Progress), asset: &Asset, target: &Path) -> Result<String, String> {
    let url = &asset.url;
    let client = http_client(Duration::from_secs(30 * 60))?;
    let mut response = client.get(url).send().await.map_err(|e| {
        log(
            "FFmpeg: the download could not start",
            &format!("{url}: {e}"),
        );
        "ffmpeg.network_error"
    })?;
    if !response.status().is_success() {
        log(
            "FFmpeg: the server refused the download",
            &format!("{url}: {}", response.status()),
        );
        return Err("ffmpeg.network_error".into());
    }
    let mut file = tokio::fs::File::create(target).await.map_err(|e| {
        log("FFmpeg: the download could not be written", &e.to_string());
        "ffmpeg.write_failed"
    })?;
    let total = asset.bytes;
    let mut received = 0u64;
    let mut hash = Sha256::new();
    let mut shown = Instant::now();
    report(Progress { received, total });
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        log("FFmpeg: the download was interrupted", &e.to_string());
        "ffmpeg.network_error"
    })? {
        received += chunk.len() as u64;
        if received > total {
            log(
                "FFmpeg: the download is larger than expected",
                &format!("{received} > {total}"),
            );
            return Err("ffmpeg.corrupt".into());
        }
        hash.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| {
            log("FFmpeg: the download could not be written", &e.to_string());
            "ffmpeg.write_failed"
        })?;
        if shown.elapsed() > Duration::from_millis(150) {
            report(Progress { received, total });
            shown = Instant::now();
        }
    }
    file.sync_all().await.map_err(|e| {
        log("FFmpeg: the download could not be saved", &e.to_string());
        "ffmpeg.write_failed"
    })?;
    report(Progress { received, total });
    Ok(format!("{:x}", hash.finalize()))
}

/// Unpacks the checked download, checks the program and puts it in place with the manifest it came
/// from; older builds are removed.
fn unpack(
    program_sha256: &str,
    manifest_text: &str,
    download: &Path,
    folder: &Path,
    program: &Path,
    tools: &Path,
) -> Result<(), String> {
    let write_failed = |summary: &str, error: io::Error| {
        log(summary, &error.to_string());
        "ffmpeg.write_failed".to_string()
    };
    fs::create_dir_all(folder)
        .map_err(|e| write_failed("FFmpeg: its folder could not be created", e))?;
    let partial = folder.join("ffmpeg.part");
    let source = fs::File::open(download)
        .map_err(|e| write_failed("FFmpeg: the download could not be read", e))?;
    let mut decoder = flate2::read::GzDecoder::new(source).take(MAX_PROGRAM_BYTES + 1);
    let mut output = fs::File::create(&partial)
        .map_err(|e| write_failed("FFmpeg: the program could not be written", e))?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let read = decoder.read(&mut buffer).map_err(|e| {
            log("FFmpeg: the download could not be unpacked", &e.to_string());
            "ffmpeg.corrupt".to_string()
        })?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > MAX_PROGRAM_BYTES {
            log(
                "FFmpeg: the program is larger than allowed",
                &size.to_string(),
            );
            return Err("ffmpeg.corrupt".into());
        }
        hash.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|e| write_failed("FFmpeg: the program could not be written", e))?;
    }
    output
        .sync_all()
        .map_err(|e| write_failed("FFmpeg: the program could not be saved", e))?;
    drop(output);
    let actual = format!("{:x}", hash.finalize());
    if actual != program_sha256 {
        crate::error_log::ignored(fs::remove_file(&partial));
        log(
            "FFmpeg: the unpacked program does not match the hash in its signed manifest",
            &actual,
        );
        return Err("ffmpeg.corrupt".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))
            .map_err(|e| write_failed("FFmpeg: the program could not be made executable", e))?;
    }
    fs::rename(&partial, program)
        .map_err(|e| write_failed("FFmpeg: the program could not be put in place", e))?;
    // Written last: a folder without it is not an installed build.
    fs::write(folder.join(super::BUILD_MANIFEST), manifest_text)
        .map_err(|e| write_failed("FFmpeg: its manifest could not be written", e))?;
    *crate::error_log::lock(&super::VERIFIED) = Some(program.to_path_buf());
    remove_other_builds(tools, folder);
    Ok(())
}

/// Once per run, a while after start-up: when Spark's FFmpeg is installed, installs a newer signed
/// build if one was published, and removes builds left behind by an earlier update.
pub fn update_later() {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(UPDATE_DELAY).await;
        let has_build = tauri::async_runtime::spawn_blocking(|| super::installed().is_some())
            .await
            .unwrap_or(false);
        if !has_build {
            return;
        }
        // Failures are already in the log; the next run tries again.
        if install_reporting(|_| {}).await.is_err() {
            return;
        }
        let tidied = tauri::async_runtime::spawn_blocking(|| {
            if let (Some(tools), Some(build)) = (super::tools_folder(), super::installed()) {
                remove_other_builds(tools, &build.folder);
            }
        })
        .await;
        crate::error_log::ignored(tidied);
    });
}

/// Removes the folders of other FFmpeg builds.
fn remove_other_builds(tools: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(tools) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let old = path != keep
            && path.is_dir()
            && entry.file_name().to_string_lossy().starts_with("ffmpeg-");
        if old {
            crate::error_log::ignored(fs::remove_dir_all(&path));
        }
    }
}

/// Removes Spark's FFmpeg. A system FFmpeg is left alone.
pub async fn remove() -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(tools) = super::tools_folder().cloned() else {
        return Ok(());
    };
    *crate::error_log::lock(&super::VERIFIED) = None;
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(entries) = fs::read_dir(&tools) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // The newest manifest seen stays: it keeps older ones from being accepted again.
            if name.starts_with("ffmpeg-") && name != super::LATEST_MANIFEST {
                let path: PathBuf = entry.path();
                let removed = if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                };
                if let Err(error) = removed {
                    log(
                        "FFmpeg could not be removed",
                        &format!("{}: {error}", path.display()),
                    );
                    return Err("ffmpeg.write_failed".to_string());
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| {
        log("FFmpeg: removing it stopped unexpectedly", &e.to_string());
        "ffmpeg.write_failed".to_string()
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            file_sha256(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn unpacks_only_the_program_whose_hash_matches() {
        let folder = tempfile::tempdir().unwrap();
        let tools = folder.path();
        let download = tools.join("ffmpeg-download.part");
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"program").unwrap();
        fs::write(&download, encoder.finish().unwrap()).unwrap();
        let build = tools.join("ffmpeg-new");
        let old = tools.join("ffmpeg-old");
        fs::create_dir_all(&old).unwrap();
        let program = build.join("ffmpeg");

        assert_eq!(
            unpack("0", "{}", &download, &build, &program, tools),
            Err("ffmpeg.corrupt".into())
        );
        assert!(!program.exists());

        let hash = format!("{:x}", Sha256::digest(b"program"));
        unpack(&hash, "signed", &download, &build, &program, tools).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"program");
        assert_eq!(fs::read(build.join("manifest.json")).unwrap(), b"signed");
        assert!(!old.exists(), "older builds are removed");
    }

    /// The published build, end to end. Run with `cargo test --lib published_build -- --ignored`.
    #[tokio::test]
    #[ignore = "downloads FFmpeg from GitHub"]
    async fn downloads_checks_installs_and_removes_the_published_build() {
        let data = tempfile::tempdir().unwrap();
        super::super::init(data.path());
        let reports = std::sync::atomic::AtomicUsize::new(0);
        install_reporting(|_| {
            reports.fetch_add(1, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert!(reports.load(Ordering::Relaxed) >= 2, "progress is reported");
        let program = super::super::program().expect("installed and its hash matches");
        let version = std::process::Command::new(&program)
            .arg("-version")
            .output()
            .unwrap();
        let installed = super::super::installed().unwrap();
        assert!(String::from_utf8_lossy(&version.stdout)
            .starts_with(&format!("ffmpeg version {}", installed.manifest.version)));
        remove().await.unwrap();
        assert!(super::super::program().is_none());
    }
}
