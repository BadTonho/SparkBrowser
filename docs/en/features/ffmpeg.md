# FFmpeg on demand

[Português](../../pt-BR/features/ffmpeg.md)

Spark can download a small build of [FFmpeg](https://ffmpeg.org/) the first time something needs it. Nothing is downloaded until then, and the installer does not include it.

## What it is used for

- **Videos whose sound is in a separate track.** Some HLS streams, such as Reddit's, deliver the picture and the sound in two playlists. [Download video](video-download.md) saves both tracks and FFmpeg joins them into one `.mp4` without re-encoding, so it is fast and loses no quality.
- **Video previews in Downloads.** The first frame of MP4, MOV, WebM and MKV files in the [downloads panel](downloads-popover.md).

## How it is downloaded

- **From a video.** A quality whose sound is separate shows a note with the download size, and its button reads **Get FFmpeg and download**. Pressing it downloads FFmpeg, showing the progress on the button, and then the video.
- **From Settings.** **Settings → Downloads → FFmpeg** shows whether it is installed, with **Download** and **Remove**.

The file comes from a release of the [spark-tools](https://github.com/TonhoStudios/spark-tools) repository (`ffmpeg-<version>-<build>`). Which file to download, with its SHA-256 and the SHA-256 of the program inside, is in a manifest signed with that repository's key. Spark only uses a manifest whose signature matches the key built into it. Before the download is unpacked its SHA-256 is compared with the manifest, and so is the program after it is unpacked. A file that does not match is discarded. The program is kept in the `tools/ffmpeg-<version>-<build>` folder of Spark's data folder, shared by all profiles. Spark checks it again the first time it uses it in each run, and does not use a program that was changed on disk.

## Updates

A new FFmpeg build can be published without a new Spark release. Once per run, 90 seconds after start-up, Spark checks the signed manifest if its own FFmpeg is installed. When there is a newer build it is downloaded and checked in the background, and the older one is removed. Spark never goes back to a manifest older than one it has already seen. When the repository cannot be reached, Spark uses the manifest built into it.

When Spark's own copy is not installed, an `ffmpeg` found on `PATH` is used instead. This is common on Linux, where distributions package FFmpeg. As for the previews, a program inside the download folders, the temporary folder or the current folder is never used.

## The build

FFmpeg 9.1 (about 2.5 MB to download), licensed under LGPL 2.1 or later, with no GPL or non-free parts. It contains only what Spark needs: reading MP4, MOV, Matroska/WebM, MPEG-TS, AAC and MP3, writing MP4, the H.264, HEVC, VP8, VP9 and MPEG-4 decoders and the PNG encoder for previews, and no network access. On Windows it is a single `ffmpeg.exe`. On Linux it is one `ffmpeg` program that needs only the system C library. Builds exist for Windows and Linux on x86-64. On other systems only an FFmpeg on `PATH` can be used. The release also carries the FFmpeg source it was built from and its license.

## Running it

FFmpeg runs as a separate program without a console window and with an empty environment. It reads only local files (`-protocol_whitelist file`) and copies one video track and one audio track (`-c copy`). Pausing or cancelling the download stops it, and it is stopped after 30 minutes in any case. Its messages are written to the error log when joining fails. The temporary tracks are deleted afterwards.

## Errors

Every failure is written to the [error log](error-log.md) under `ffmpeg`, with the step that failed: checking the manifest, download, hash, unpacking, putting the program in place, or joining the tracks. In the interface, a failed download shows *FFmpeg could not be downloaded*, and a failed join shows *The video and its sound could not be joined* in the downloads panel.

Maintainers: how to publish a new build is in [FFmpeg tools](../contributing/ffmpeg-tools.md).
