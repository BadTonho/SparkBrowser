//! Downloads, checks, installs and removes Spark's FFmpeg.
use super::release::{self, Asset};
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

/// Downloads and installs FFmpeg when it is not installed yet, sending the progress to the browser
/// interface. Requests made while a download runs wait for it. Errors are stable codes for the
/// interface (`ffmpeg.*`).
pub async fn install(app: &AppHandle) -> Result<(), String> {
    install_reporting(|progress| {
        crate::error_log::ignored(crate::security::emit_shell(app, PROGRESS_EVENT, progress));
    })
    .await
}

async fn install_reporting(report: impl Fn(Progress)) -> Result<(), String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    if installed_now().await {
        return Ok(());
    }
    let asset = release::asset().ok_or("ffmpeg.unavailable")?;
    let tools = super::tools_folder().ok_or("ffmpeg.unavailable")?.clone();
    let folder = super::folder().ok_or("ffmpeg.unavailable")?;
    let program = super::program_path().ok_or("ffmpeg.unavailable")?;
    BUSY.store(true, Ordering::Release);
    let result = download_and_install(&report, asset, &tools, &folder, &program).await;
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
            release::VERSION,
        ),
        Err(code) => log("FFmpeg could not be installed", code),
    }
    result
}

async fn installed_now() -> bool {
    tauri::async_runtime::spawn_blocking(|| super::program().is_some())
        .await
        .unwrap_or(false)
}

async fn download_and_install(
    report: &impl Fn(Progress),
    asset: &'static Asset,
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
    let compressed_hash = fetch(report, asset, &download).await?;
    if compressed_hash != asset.compressed_sha256 {
        log(
            "FFmpeg: the download does not match the hash in Spark",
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
        unpack(asset, &download, &folder, &program, &tools)
    })
    .await
    .map_err(|e| {
        log("FFmpeg: unpacking stopped unexpectedly", &e.to_string());
        "ffmpeg.write_failed".to_string()
    })?
}

/// Writes the release file to `target` and returns its SHA-256.
async fn fetch(report: &impl Fn(Progress), asset: &Asset, target: &Path) -> Result<String, String> {
    let url = release::url(asset);
    let client = crate::network::http::client()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(30 * 60))
        .build()
        .map_err(|e| {
            log("FFmpeg: the HTTP client could not be built", &e.to_string());
            "ffmpeg.network_error"
        })?;
    let mut response = client.get(&url).send().await.map_err(|e| {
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
    let total = asset.compressed_bytes;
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

/// Unpacks the checked download, checks the program and puts it in place; older builds are removed.
fn unpack(
    asset: &Asset,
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
    if actual != asset.program_sha256 {
        crate::error_log::ignored(fs::remove_file(&partial));
        log(
            "FFmpeg: the unpacked program does not match the hash in Spark",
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
    *crate::error_log::lock(&super::VERIFIED) = Some(program.to_path_buf());
    remove_other_builds(tools, folder);
    Ok(())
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
            if entry.file_name().to_string_lossy().starts_with("ffmpeg-") {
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

        let wrong = Asset {
            file: "",
            compressed_sha256: "",
            compressed_bytes: 0,
            program_sha256: "0",
        };
        assert_eq!(
            unpack(&wrong, &download, &build, &program, tools),
            Err("ffmpeg.corrupt".into())
        );
        assert!(!program.exists());

        let hash = format!("{:x}", Sha256::digest(b"program"));
        let right = Asset {
            file: "",
            compressed_sha256: "",
            compressed_bytes: 0,
            program_sha256: Box::leak(hash.into_boxed_str()),
        };
        unpack(&right, &download, &build, &program, tools).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"program");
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
        assert!(String::from_utf8_lossy(&version.stdout)
            .starts_with(&format!("ffmpeg version {}", release::VERSION)));
        remove().await.unwrap();
        assert!(super::super::program().is_none());
    }
}
