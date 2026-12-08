//! Joins a video track and an audio track into one MP4 without re-encoding.
use crate::downloads::manager::Control;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// Copying tracks is fast; even a long film takes far less than this.
const LIMIT: Duration = Duration::from_secs(30 * 60);
/// The last part of FFmpeg's own message kept for the error log.
const MAX_MESSAGE: usize = 2000;

/// The command line: only local files, the first video track of `video`, the first audio track of
/// `audio`, copied as they are into an MP4 whose index is at the start (so it plays while loading).
pub fn arguments(video: &Path, audio: &Path, output: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = [
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-protocol_whitelist",
        "file",
        "-i",
    ]
    .iter()
    .map(Into::into)
    .collect();
    args.push(video.into());
    args.extend(["-protocol_whitelist", "file", "-i"].map(Into::into));
    args.push(audio.into());
    args.extend(
        [
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c",
            "copy",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
            "-y",
        ]
        .map(Into::into),
    );
    args.push(output.into());
    args
}

/// Runs FFmpeg on the two files. Stops (and kills it) when the download is paused or cancelled.
pub async fn join(
    program: &Path,
    video: &Path,
    audio: &Path,
    output: &Path,
    messages: &Path,
    control: &Control,
) -> Result<(), String> {
    let log_file = fs::File::create(messages).map_err(|e| {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "ffmpeg",
            "Joining the tracks: the message file could not be created",
            &e.to_string(),
        );
        "video.merge_failed".to_string()
    })?;
    let mut command = Command::new(program);
    command
        .args(arguments(video, audio, output))
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log_file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        command.creation_flags(CREATE_NO_WINDOW.0);
        for key in ["SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
    }
    let mut child = command.spawn().map_err(|e| {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "ffmpeg",
            "Joining the tracks: FFmpeg could not be started",
            &format!("{}: {e}", program.display()),
        );
        "video.merge_failed".to_string()
    })?;
    let started = Instant::now();
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => {}
            Err(error) => break Err(format!("waiting for FFmpeg failed: {error}")),
        }
        if control.requested.load(Ordering::Acquire) != 0 {
            stop(&mut child);
            return Err("downloads.stopped".into());
        }
        if started.elapsed() > LIMIT {
            stop(&mut child);
            break Err(format!(
                "FFmpeg took more than {} minutes",
                LIMIT.as_secs() / 60
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let message = fs::read(messages)
        .map(|bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let start = text.len().saturating_sub(MAX_MESSAGE);
            text.get(start..).unwrap_or_default().trim().to_string()
        })
        .unwrap_or_default();
    match outcome {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => {
            crate::error_log::report(
                crate::error_log::Level::Error,
                "ffmpeg",
                "Joining the video and audio tracks failed",
                &format!("{status}: {message}"),
            );
            Err("video.merge_failed".into())
        }
        Err(reason) => {
            crate::error_log::report(
                crate::error_log::Level::Error,
                "ffmpeg",
                "Joining the video and audio tracks failed",
                &format!("{reason}: {message}"),
            );
            Err("video.merge_failed".into())
        }
    }
}

fn stop(child: &mut std::process::Child) {
    match child.kill() {
        Ok(()) => crate::error_log::ignored(child.wait()),
        Err(error) => crate::error_log::ignored(Err::<(), _>(error)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn copies_one_video_and_one_audio_track_from_local_files() {
        let args: Vec<String> =
            super::arguments("v.ts".as_ref(), "a.aac".as_ref(), "out.part".as_ref())
                .into_iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
        assert_eq!(
            args.join(" "),
            "-nostdin -hide_banner -loglevel error -protocol_whitelist file -i v.ts -protocol_whitelist file -i a.aac \
             -map 0:v:0 -map 1:a:0 -c copy -movflags +faststart -f mp4 -y out.part"
        );
    }
}
