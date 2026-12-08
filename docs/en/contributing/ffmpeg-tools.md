# FFmpeg tools

[Português](../../pt-BR/contributing/ffmpeg-tools.md)

How the FFmpeg build that Spark downloads on demand ([FFmpeg on demand](../features/ffmpeg.md)) is published, and how Spark finds it.

## Where it lives

The build is published by a separate repository, [TonhoStudios/spark-tools](https://github.com/TonhoStudios/spark-tools), so a new FFmpeg build reaches users without a new Spark release. That repository holds the build script (`ffmpeg/build.sh`), the workflow (`.github/workflows/ffmpeg.yml`), the signing scripts and the signed manifest (`manifests/ffmpeg.json`). Its README explains the manifest format.

It is also linked into this repository as a git submodule at [`tools/spark-tools`](../../../tools/spark-tools), so both can be edited in the same workspace:

- Clone with `git clone --recurse-submodules`, or run `git submodule update --init` in an existing clone.
- Changes inside `tools/spark-tools` are committed and pushed **to spark-tools**. Spark then records the new commit of the submodule in a commit of its own.
- The workflow commits each new manifest to spark-tools directly. Run `git submodule update --remote tools/spark-tools` to bring it in.
- Spark builds without the submodule: CI and the packages do not fetch it, and the manifest built into Spark is a copy (see below).

## Publishing a build

1. In spark-tools, run **Actions → FFmpeg** with the FFmpeg version (a release listed on [ffmpeg.org](https://ffmpeg.org/download.html), for example `9.1`) and a new build number. From the command line: `gh workflow run ffmpeg.yml -R TonhoStudios/spark-tools -f version=9.1 -f build=2`.
2. The workflow builds `linux-x86_64` (on Ubuntu 22.04, so it runs where the AppImage runs) and `windows-x86_64` (cross-compiled with MinGW-w64). The script checks the FFmpeg source against the FFmpeg release signing key and zlib against its SHA-256 before building.
3. It publishes the release `ffmpeg-<version>-<build>` with the `.gz` files Spark downloads, `SHA256SUMS`, the FFmpeg source and `COPYING.LGPLv2.1`.
4. It writes `manifests/ffmpeg.json`: for each system the download URL, its size and SHA-256, and the SHA-256 of the program inside, with a serial one higher than the previous manifest. It signs it with the Ed25519 key in the `TOOLS_SIGNING_KEY` secret, checks that every download matches, and commits it to `main`.

Spark installations that have FFmpeg pick up the new build within a run or two (see below). Nothing in Spark has to change.

## How Spark uses the manifest

The code is in [`src-tauri/src/tools/ffmpeg/manifest.rs`](../../../src-tauri/src/tools/ffmpeg/manifest.rs):

- `PUBLIC_KEYS` holds the public half of the signing key. A manifest is only used if its signature matches one of them, its URLs start with the spark-tools releases address, its hashes are SHA-256 and its sizes are sensible.
- `manifest.json`, next to the code, is a copy of `manifests/ffmpeg.json` built into Spark. It is used when the repository cannot be reached, and its serial is the lowest Spark accepts.
- Before installing, Spark downloads the manifest from `main`. A newer one is saved as `tools/ffmpeg-manifest.json` in the data folder. A manifest with a lower serial than one already seen is refused, so an old manifest cannot be replayed. Removing FFmpeg keeps that file.
- Each installed build keeps, in its folder (`tools/ffmpeg-<version>-<build>`), the manifest it was installed from. Spark uses the newest signed one and checks the program against its hash.
- Once per run, 90 seconds after start-up, Spark checks for a newer build if its own FFmpeg is installed, installs it in the background and removes older builds.

When a Spark release is prepared, copy the current `manifests/ffmpeg.json` into `src-tauri/src/tools/ffmpeg/manifest.json`, so new installations start from the latest build. The Rust test `the_bundled_manifest_is_signed_and_has_every_system` and `tests/ffmpeg-tools.test.mjs` check the copy. When the submodule is checked out, `tests/ffmpeg-tools.test.mjs` also fails while the copy is older than `tools/spark-tools/manifests/ffmpeg.json`, as a reminder to copy it.

## The signing key

- The private key is the `TOOLS_SIGNING_KEY` secret of the `signing` environment of spark-tools, which only workflows running from `main` can read. The workflow checks it against the public key before building. The maintainer keeps a copy offline (outside every repository). Without it, no new manifest can be published.
- The public key is in spark-tools (`keys/signing-key.pub.pem`) and in `PUBLIC_KEYS`.
- To replace the key, add the new public key to `PUBLIC_KEYS` and release Spark first. Only then change the secret and the public key in spark-tools. Remove the old key from Spark in a later release.

## What the build contains

Only what Spark runs: the `file` and `pipe` protocols; the MOV/MP4, Matroska, MPEG-TS, AAC and MP3 readers; the MP4 writer and the `image2pipe` writer; the H.264, HEVC, VP8, VP9 and MPEG-4 video decoders; the AAC, MP3, AC-3 and Opus audio decoders (only so a raw audio track's sample rate can be read); the PNG encoder; scaling; and the stream-copy filters. There is no network, no device access, no GPL or non-free code. To support more formats, enable them in `ffmpeg/build.sh` in spark-tools and publish a new build.
