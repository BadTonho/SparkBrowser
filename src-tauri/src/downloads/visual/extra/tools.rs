use super::{decode, encode, Preview, MAX_PNG};
use image::ImageFormat;
#[cfg(windows)]
use std::env;
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_PDF: u64 = 32 * 1024 * 1024;
const MAX_VIDEO: u64 = 128 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(3);
const INPUT: &str = "preview-input";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Converter {
    Pdf,
    Mov,
    Matroska,
}

impl Converter {
    pub(super) fn detect(header: &[u8], extension: &str) -> Option<Self> {
        if header.starts_with(b"%PDF-") {
            Some(Self::Pdf)
        } else if ["mp4", "mov"]
            .iter()
            .any(|ext| extension.eq_ignore_ascii_case(ext))
            && matches!(
                header.get(4..8),
                Some(b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free")
            )
        {
            Some(Self::Mov)
        } else if header.starts_with(b"\x1a\x45\xdf\xa3")
            && ["mkv", "webm"]
                .iter()
                .any(|ext| extension.eq_ignore_ascii_case(ext))
        {
            Some(Self::Matroska)
        } else {
            None
        }
    }
}

pub(super) fn thumbnail(tool: Converter, file: fs::File, size: u64, root: &Path) -> Preview {
    let (name, limit) = match tool {
        Converter::Pdf => ("pdftoppm", MAX_PDF),
        _ => ("ffmpeg", MAX_VIDEO),
    };
    if size > limit {
        return Ok(None);
    }
    // Spark's own FFmpeg (downloaded on demand and checked), otherwise a program on `PATH`.
    let found = match tool {
        Converter::Pdf => None,
        _ => crate::tools::ffmpeg::program(),
    };
    let Some(program) = found.or_else(|| crate::tools::system::find(name, root)) else {
        return Ok(None);
    };

    let workspace = tempfile::tempdir()
        .map_err(|_| "Download preview could not create a temporary directory")?;
    let preview = convert(tool, file, limit, &program, workspace.path());
    if workspace.close().is_err() {
        crate::error_log::warn("Download preview could not clean up its temporary directory");
    }
    preview
}

fn convert(
    tool: Converter,
    file: fs::File,
    limit: u64,
    program: &Path,
    workspace: &Path,
) -> Preview {
    let mut input = fs::File::create_new(workspace.join(INPUT))
        .map_err(|_| "Download preview could not create the temporary converter input")?;
    let copied = io::copy(&mut file.take(limit + 1), &mut input)
        .map_err(|_| "Download preview could not copy the converter input")?;
    if copied > limit {
        return Err("Download preview converter input grew beyond the size limit");
    }
    drop(input);
    let mut command = Command::new(program);
    command
        .current_dir(workspace)
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        command.creation_flags(CREATE_NO_WINDOW.0);
        for key in ["SystemRoot", "WINDIR"] {
            if let Some(value) = env::var_os(key) {
                command.env(key, value);
            }
        }
    }

    let error = match tool {
        Converter::Pdf => {
            command.args([
                "-f",
                "1",
                "-l",
                "1",
                "-singlefile",
                "-scale-to",
                "96",
                "-png",
                INPUT,
            ]);
            "Download preview failed while converting the PDF with pdftoppm"
        }
        Converter::Mov | Converter::Matroska => {
            // MOV/MP4 may require seeking to metadata at the end of the input.
            command.args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
                "-max_alloc",
                "67108864",
                "-threads",
                "1",
                "-filter_threads",
                "1",
            ]);
            match tool {
                Converter::Mov => {
                    command.args(["-f", "mov", "-enable_drefs", "0", "-use_absolute_path", "0"])
                }
                _ => command.args(["-f", "matroska"]),
            };
            command.args([
                "-i",
                INPUT,
                "-map",
                "0:V:0",
                "-frames:v",
                "1",
                "-threads",
                "1",
                "-vf",
                "scale=96:96:force_original_aspect_ratio=decrease,setsar=1",
                "-c:v",
                "png",
                "-f",
                "image2pipe",
                "pipe:1",
            ]);
            "Download preview failed while converting the video with ffmpeg"
        }
    };
    let png = run(&mut command).map_err(|reason| match reason {
        RunError::Timeout => "Download preview converter exceeded its three-second time limit",
        RunError::OutputLimit => "Download preview converter exceeded its PNG size limit",
        RunError::Io => error,
    })?;
    decode(&png, ImageFormat::Png, super::super::THUMBNAIL_SIDE)
        .and_then(encode)
        .map(Some)
        .ok_or("Download preview converter returned an invalid PNG")
}

#[derive(Debug)]
enum RunError {
    Timeout,
    OutputLimit,
    Io,
}

fn run(command: &mut Command) -> Result<Vec<u8>, RunError> {
    let deadline = Instant::now() + TIMEOUT;
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| RunError::Io)?;
    let (send, receive) = mpsc::channel();
    let reader = child.stdout.take().ok_or(RunError::Io).and_then(|stdout| {
        thread::Builder::new()
            .name("download-preview-output".into())
            .spawn(move || {
                let mut png = Vec::new();
                let result = match stdout.take(MAX_PNG as u64 + 1).read_to_end(&mut png) {
                    Err(_) => Err(RunError::Io),
                    Ok(_) if png.len() > MAX_PNG => Err(RunError::OutputLimit),
                    Ok(_) => Ok(png),
                };
                // A timeout can close the receiver before the pipe finishes draining.
                drop(send.send(result));
            })
            .map_err(|_| RunError::Io)
    });
    let result = reader.and_then(|_| {
        let png = receive
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|reason| match reason {
                mpsc::RecvTimeoutError::Timeout => RunError::Timeout,
                mpsc::RecvTimeoutError::Disconnected => RunError::Io,
            })??;
        loop {
            if let Some(status) = child.try_wait().map_err(|_| RunError::Io)? {
                return if status.success() {
                    Ok(png)
                } else {
                    Err(RunError::Io)
                };
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(RunError::Timeout);
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        }
    });
    if result.is_err() {
        match child.try_wait() {
            Ok(Some(_)) => {}
            state => {
                crate::error_log::ignored(state);
                match child.kill() {
                    Ok(()) => crate::error_log::ignored(child.wait()),
                    Err(error) => crate::error_log::ignored(Err::<(), _>(error)),
                }
            }
        }
    }
    result
}
