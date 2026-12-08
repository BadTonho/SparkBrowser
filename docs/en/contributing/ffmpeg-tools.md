# FFmpeg tools

[Português](../../pt-BR/contributing/ffmpeg-tools.md)

How to publish the FFmpeg build that Spark downloads on demand ([FFmpeg on demand](../features/ffmpeg.md)), and how to point Spark at it.

## Publishing a build

1. In GitHub, run **Actions → FFmpeg tools** with the FFmpeg version (a release listed on [ffmpeg.org](https://ffmpeg.org/download.html), for example `9.1`) and a build number (`1`, raised to publish the same version again).
2. The workflow runs [`tools/ffmpeg/build.sh`](../../../tools/ffmpeg/build.sh) for `linux-x86_64` (on Ubuntu 22.04, so it runs where the AppImage runs) and `windows-x86_64` (cross-compiled with MinGW-w64). The script checks the FFmpeg source against the FFmpeg release signing key and zlib against its SHA-256 before building.
3. It publishes the release `tools-ffmpeg-<version>-<build>` with:
   - `ffmpeg-<version>-linux-x86_64.gz` and `ffmpeg-<version>-windows-x86_64.exe.gz`, the files Spark downloads;
   - `SHA256SUMS`, with the hashes of the `.gz` files, of the programs inside them and of the source;
   - `SIZES`, the sizes of the `.gz` files;
   - the FFmpeg source (`ffmpeg-<version>.tar.xz`) and `COPYING.LGPLv2.1`, which the LGPL asks to be offered with the program.

The release is never marked **latest**, and its tag does not start with `v`. The updater only reads `v…` tags, and the Copr workflow only runs for them, so the release is not taken for a Spark version.

## Pointing Spark at it

In [`src-tauri/src/tools/ffmpeg/release.rs`](../../../src-tauri/src/tools/ffmpeg/release.rs):

- `VERSION` and `BUILD` must match the release tag, and each `file` must match the version.
- For each system, copy from `SHA256SUMS` the hash of the `.gz` file into `compressed_sha256` and the hash of the program into `program_sha256`, and copy from `SIZES` the size into `compressed_bytes`.

While a hash is empty, Spark offers no download for that system; it can still use an FFmpeg on `PATH`. `tests/ffmpeg-tools.test.mjs` checks that the version is the same in the code and the workflow, that the build stays LGPL and that the commands are registered.

A new build goes into a folder of its own (`tools/ffmpeg-<version>-<build>`). When a user downloads it, older builds are removed.

## What the build contains

Only what Spark runs: the `file` and `pipe` protocols; the MOV/MP4, Matroska, MPEG-TS, AAC and MP3 readers; the MP4 writer and the `image2pipe` writer; the H.264, HEVC, VP8, VP9 and MPEG-4 decoders; the PNG encoder; scaling; and the stream-copy filters. There is no network, no device access, no GPL or non-free code. To support more formats, enable them in `build.sh`, publish a new build and update `release.rs`.
